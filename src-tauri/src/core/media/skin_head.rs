//! Left-facing G10-RG-D3 head projection. Units are logical cells (2x2 sprite pixels).
use std::io::Cursor;
type Pixel = [u8; 4];

fn over(bg: Pixel, fg: Pixel) -> Pixel {
    if fg[3] == 0 {
        return bg;
    }
    // Pillow's seven fractional bits keep partially transparent edges consistent.
    let div = |x: u32| ((x >> 8) + x) >> 8;
    let a = u32::from(fg[3]);
    let total = a * 255 + u32::from(bg[3]) * (255 - a);
    let w = a * 255 * 255 * 128 / total;
    let mut out = [0; 4];
    for i in 0..3 {
        out[i] =
            (div(u32::from(fg[i]) * w + u32::from(bg[i]) * (255 * 128 - w) + 128 * 128) >> 7) as u8;
    }
    out[3] = div(total + 128) as u8;
    out
}

fn light(mut p: Pixel, factor: f64) -> Pixel {
    for value in &mut p[..3] {
        let x = f64::from(*value) / 255.;
        let y = (if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }) * factor;
        *value = ((if y <= 0.0031308 {
            12.92 * y
        } else {
            1.055 * y.powf(1. / 2.4) - 0.055
        }) * 255.)
            .round() as u8;
    }
    p
}

fn columns(at: impl Fn(usize, usize) -> Pixel) -> [usize; 6] {
    let mut v: [[[i64; 4]; 8]; 8] = std::array::from_fn(|x| {
        std::array::from_fn(|y| {
            let p = over(at(x, y), at(x + 32, y));
            [p[0], p[1], p[2], 255].map(|c| i64::from(c) * i64::from(p[3]))
        })
    });
    let mut sig = v;
    for col in &mut sig {
        col.sort();
    }
    let reflected = sig.iter().cmp(sig.iter().rev()).is_gt();
    if reflected {
        v.reverse();
    }
    let distances: [[i64; 8]; 8] = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            v[i].iter()
                .flatten()
                .zip(v[j].iter().flatten())
                .map(|(a, b)| (a - b).pow(2))
                .sum()
        })
    });
    // All increasing 6-of-8 plans are obtained by dropping exactly two columns.
    let mut best = (i64::MAX, i64::MAX, [0; 6]);
    for a in 0..7 {
        for b in a + 1..8 {
            let plan = std::array::from_fn(|j| j + usize::from(j >= a) + usize::from(j + 1 >= b));
            let mut error = 0;
            let mut shift = 0;
            for (j, &k) in plan.iter().enumerate() {
                let overlap = |x: usize| {
                    ((j + 1) * 8)
                        .min((x + 1) * 6)
                        .saturating_sub((j * 8).max(x * 6)) as i64
                };
                if overlap(k) == 0 {
                    error = i64::MAX;
                    break;
                }
                for (u, d) in distances[k].iter().enumerate() {
                    error += overlap(u) * d;
                }
                shift += ((2 * k + 1) as i64 * 6 - (2 * j + 1) as i64 * 8).pow(2);
            }
            best = best.min((error, shift, plan));
        }
    }
    if reflected {
        best.2.reverse();
        best.2.map(|x| 7 - x)
    } else {
        best.2
    }
}

type Head = [Pixel; 26 * 22];
fn project(bytes: &[u8]) -> Result<(Head, Vec<Pixel>, bool), String> {
    if bytes.len() > 65536 {
        return Err("skin_too_large".into());
    }
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(png::Limits { bytes: 1024 * 1024 });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|_| "skin_decode_failed")?;
    let info = reader.info();
    if info.width != 64 || !matches!(info.height, 32 | 64) || info.animation_control.is_some() {
        return Err("skin_unsupported_size".into());
    }
    let mut pixels = vec![0; 64 * 64 * 4];
    let frame = reader
        .next_frame(&mut pixels)
        .map_err(|_| "skin_decode_failed")?;
    reader.finish().map_err(|_| "skin_decode_failed")?;
    let n = frame.color_type.samples();
    let atlas: Vec<Pixel> = (0..64 * 64)
        .map(|k| {
            let i = k * n;
            let c = pixels[i];
            match n {
                1 => [c, c, c, 255],
                2 => [c, c, c, pixels[i + 1]],
                3 => [c, pixels[i + 1], pixels[i + 2], 255],
                _ => [c, pixels[i + 1], pixels[i + 2], pixels[i + 3]],
            }
        })
        .collect();
    let at = |x: usize, y: usize| atlas[(y + 8) * 64 + x];
    let cols = columns(|x, y| at(x + 16, y));
    let mut canvas = [[0; 4]; 26 * 22];
    for side in [true, false] {
        let (start, width) = if side { (19, 4) } else { (3, 16) };
        let tex = |x: usize, y: usize, layer: usize| {
            if !side {
                return at(8 + x / 2 + layer, y / 2);
            }
            // Each 6 -> 4 medoid cell has exactly two candidates with weights 2:1.
            let sample = |i: usize| at(16 + cols[i] + layer, y / 2);
            let main = sample([0, 2, 3, 5][x]);
            light(
                if main[3] == 0 {
                    sample([1, 1, 4, 4][x])
                } else {
                    main
                },
                0.58,
            )
        };
        for y in 0..16 {
            for x in 0..width {
                let alpha = if y == 0 {
                    0
                } else {
                    u32::from(tex(x, y - 1, 32)[3]) * (255 - u32::from(tex(x, y, 32)[3])) / 255
                };
                canvas[(y + 3) * 26 + start + x] =
                    light(tex(x, y, 0), 1. - 0.16 * f64::from(alpha) / 255.);
            }
        }
        for y in 0usize..18 {
            for x in 0usize..if side { 4 } else { 18 } {
                let p = tex(
                    if side { x } else { x.saturating_sub(1).min(15) },
                    y.saturating_sub(1).min(15),
                    32,
                );
                let i = (y + 2) * 26 + (if side { start + 1 } else { start - 1 }) + x;
                canvas[i] = over(canvas[i], p);
            }
        }
    }
    if canvas.iter().all(|p| p[3] == 0) {
        return Err("skin_empty_head".into());
    }
    Ok((canvas, atlas, frame.height == 64))
}

pub fn render(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let (canvas, _, _) = project(bytes)?;
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 52, 44);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|_| "skin_encode_failed")?;
    let mut rgba = Vec::with_capacity(52 * 44 * 4);
    for y in 0..44 {
        for x in 0..52 {
            rgba.extend_from_slice(&canvas[y / 2 * 26 + x / 2]);
        }
    }
    writer
        .write_image_data(&rgba)
        .map_err(|_| "skin_encode_failed")?;
    writer.finish().map_err(|_| "skin_encode_failed")?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn matches_left_head_reference() -> Result<(), Box<dyn std::error::Error>> {
        let mut input = Vec::new();
        let mut encoder = png::Encoder::new(&mut input, 64, 64);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        let mut atlas = Vec::new();
        for i in 0..4096 {
            let alpha = if i % 64 < 32 { 255 } else { (i * 17) as u8 };
            atlas.extend([i as u8, (i * 29) as u8, (i * 53) as u8, alpha]);
        }
        writer.write_image_data(&atlas)?;
        writer.finish()?;
        let mut decoder = png::Decoder::new(Cursor::new(render(&input)?)).read_info()?;
        let mut pixels = vec![0; 52 * 44 * 4];
        let frame = decoder.next_frame(&mut pixels)?;
        assert_eq!((frame.width, frame.height), (52, 44));
        // SHA-256 of Pillow G10-RG-D3 render_sprite(..., pose="head-only", direction="left").
        assert_eq!(
            hex::encode(Sha256::digest(&pixels)),
            "b1c4fdc0707db27af1114734ee9d939069c812d88f0c41292b8f49a60b72354a"
        );
        assert!(render(&input[..32]).is_err());
        assert!(render(&vec![0; 65537]).is_err());
        Ok(())
    }
}
// Left-facing G10 standing pose, centred in the existing ticket wire format.
pub(super) fn ticket(bytes: &[u8]) -> Result<String, String> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let (head, atlas, modern) = project(bytes)?;
    let mut cells = [[0u8; 4]; 26 * 34];
    let tex = |x: usize, y: usize| atlas[y * 64 + x];
    let slim = modern
        && (20..32).all(|y| tex(54, y)[3] == 0 && tex(55, y)[3] == 0)
        && (52..64).all(|y| tex(46, y)[3] == 0 && tex(47, y)[3] == 0);
    let arm = if slim { 3 } else { 4 };
    let mut face = |x: usize,
                    y: usize,
                    w: usize,
                    h: usize,
                    u: usize,
                    v: usize,
                    overlay: Option<(usize, usize)>,
                    factor: f64| {
        for j in 0..h {
            let row = (2 * j + 1) * 12 / (2 * h);
            for i in 0..w {
                let mut p = tex(u + i, v + row);
                if let Some((a, b)) = overlay.filter(|_| modern) {
                    p = over(p, tex(a + i, b + row));
                }
                cells[(y + j) * 26 + x + i] = light(p, factor);
            }
        }
    };
    // The front of the torso is two cells left of the head's centre.
    face(8, 28, 4, 5, 4, 20, Some((4, 36)), 0.92);
    let (lu, lv) = if modern { (20, 52) } else { (4, 20) };
    face(12, 28, 4, 5, lu, lv, Some((4, 52)), 1.);
    face(16, 28, 2, 5, lu + 4, lv, Some((8, 52)), 0.58);
    face(7 - arm, 18, arm, 10, 44, 20, Some((44, 36)), 0.92);
    face(7, 18, 1, 10, 44 + arm, 20, Some((44 + arm, 36)), 0.58);
    face(8, 18, 8, 10, 20, 20, Some((20, 36)), 1.);
    face(16, 18, 1, 10, 28, 20, Some((28, 36)), 0.58);
    let (u, v) = if modern { (36, 52) } else { (44, 20) };
    face(17, 18, arm, 10, u, v, Some((52, 52)), 1.);
    face(17 + arm, 18, 2, 10, u + arm, v, Some((52 + arm, 52)), 0.58);
    for y in 0..19 {
        for x in 0..26 {
            let k = y * 26 + x;
            cells[k] = over(cells[k], head[k + 26]);
        }
    }
    // Fixed-size 4-bit indices, entry zero transparent. No PNG decoder at the edge.
    let mut counts = std::collections::BTreeMap::new();
    for p in cells.iter().filter(|p| p[3] >= 128) {
        *counts.entry([p[0], p[1], p[2]]).or_insert(0usize) += 1;
    }
    let mut colors: Vec<_> = counts.into_iter().collect();
    colors.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let mut palette = Vec::new();
    let distance = |a: [u8; 3], b: [u8; 3]| {
        (0..3)
            .map(|i| (i32::from(a[i]) - i32::from(b[i])).pow(2))
            .sum::<i32>()
    };
    let lossless = colors.len() <= 15;
    for (color, _) in colors {
        if lossless || palette.iter().all(|p| distance(*p, color) > 300) {
            palette.push(color);
        }
        if palette.len() == 15 {
            break;
        }
    }
    if palette.is_empty() {
        return Err("empty_skin".into());
    }
    let mut out = vec![0u8; 45 + 26 * 17];
    for (slot, p) in out[..45].as_chunks_mut::<3>().0.iter_mut().zip(&palette) {
        slot.copy_from_slice(p)
    }
    for (i, p) in cells.iter().enumerate() {
        if p[3] < 128 {
            continue;
        }
        let (index, _) = palette
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| distance(**v, [p[0], p[1], p[2]]))
            .ok_or("empty_skin")?;
        out[45 + i / 2] |= ((index + 1) as u8) << ((i % 2) * 4);
    }
    Ok(URL_SAFE_NO_PAD.encode(out))
}
#[test]
fn ticket_fixture() -> Result<(), Box<dyn std::error::Error>> {
    for arm in [3, 4] {
        check_standing_pose(arm)?;
    }
    Ok(())
}

#[cfg(test)]
fn check_standing_pose(arm: usize) -> Result<(), Box<dyn std::error::Error>> {
    let mut atlas = vec![[0u8; 4]; 4096];
    let mut fill = |x: usize, y: usize, w: usize, h: usize, rgb: [u8; 3]| {
        for j in y..y + h {
            for i in x..x + w {
                atlas[j * 64 + i] = [rgb[0], rgb[1], rgb[2], 255];
            }
        }
    };
    let hair = [57, 38, 37];
    let peach = [251, 190, 136];
    let jacket = [21, 124, 113];
    let navy = [43, 48, 65];
    let gold = [255, 185, 55];
    let white = [255, 248, 219];
    fill(8, 8, 16, 8, hair);
    fill(8, 10, 8, 6, peach);
    fill(8, 10, 2, 1, hair);
    fill(12, 10, 4, 1, hair);
    fill(15, 11, 1, 3, hair);
    fill(17, 12, 2, 3, peach);
    // Unique left-side pixels: projecting the opposite side and mirroring
    // the finished sprite must not pass this test.
    fill(16, 8, 8, 8, gold);
    for x in [9, 13] {
        fill(x, 12, 2, 1, white);
        fill(x, 12, 1, 1, navy);
        fill(x, 13, 1, 1, [244, 129, 94]);
    }
    fill(11, 14, 2, 1, hair);
    fill(40, 8, 16, 1, jacket);
    fill(45, 8, 2, 1, gold);
    fill(20, 20, 8, 12, jacket);
    fill(23, 20, 2, 12, white);
    fill(20, 20, 8, 2, gold);
    fill(25, 21, 1, 4, gold);
    for (x, y) in [(40, 20), (32, 52)] {
        let width = 8 + arm * 2;
        fill(x, y, width, 12, jacket);
        fill(x, y + 7, width, 2, white);
        fill(x, y + 9, width, 3, peach);
    }
    for (x, y) in [(4, 20), (20, 52)] {
        fill(x, y, 8, 12, navy);
        fill(x, y + 9, 8, 3, white);
        fill(x, y + 9, 4, 1, gold);
    }
    fill(36, 52, arm, 3, gold);
    fill(20, 52, 4, 3, peach);
    let mut input = Vec::new();
    let mut encoder = png::Encoder::new(&mut input, 64, 64);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&atlas.concat())?;
    writer.finish()?;
    let sprite = ticket(&input)?;
    assert_eq!(sprite.len(), 650);
    assert_eq!(ticket(&input)?, sprite);
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let packed = URL_SAFE_NO_PAD.decode(&sprite)?;
    let cell = |x: usize, y: usize| (packed[45 + y * 13 + x / 2] >> (x % 2 * 4)) & 15;
    for x in [7 - arm, 18 + arm] {
        assert_ne!(cell(x, 27), 0);
        assert_eq!(cell(x, 28), 0);
    }
    assert_eq!(cell(6 - arm, 18), 0);
    assert_ne!(cell(7, 27), cell(7, 18));
    let rgb = |x, y| {
        let end = usize::from(cell(x, y)) * 3;
        packed.get(end.saturating_sub(3)..end)
    };
    assert_eq!(rgb(19, 7), Some(&light([255, 185, 55, 255], 0.58)[..3]));
    assert_eq!(rgb(17, 18), Some(gold.as_slice()));
    assert_eq!(rgb(12, 28), Some(peach.as_slice()));
    assert_ne!(cell(17, 18), cell(7 - arm, 18));
    assert_eq!(cell(19 + arm, 18), 0);
    Ok(())
}

#[test]
#[ignore = "requires an explicitly provided local PNG"]
fn local_ticket_preview() -> Result<(), Box<dyn std::error::Error>> {
    let input = std::fs::read(std::env::var_os("HIKYOU_TEST_SKIN").ok_or("missing skin")?)?;
    println!("TICKET_FIXTURE={}", ticket(&input)?);
    Ok(())
}
