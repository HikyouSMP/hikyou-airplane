//! Read-only overworld preview. Disk data is not an authority for live presence.
use super::super::{managed_fs, paths::LauncherPaths};
use cap_std::fs::Dir;
use fastnbt::{IntArray, LongArray};
use flate2::read::{GzDecoder, ZlibDecoder};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const WIDTH: usize = 64;
const HEIGHT: usize = 48;
const STEP: usize = 2;
const SECTOR: u64 = 4096;
const NBT_LIMIT: u64 = 2 * 1024 * 1024;

#[derive(Serialize)]
pub struct Preview {
    center_x: i32,
    center_z: i32,
    step: usize,
    width: usize,
    height: usize,
    // RGB packed as integers; zero means that no terrain has been saved here.
    colors: Vec<u32>,
    player_texture: Option<String>,
    off_map_texture: Option<String>,
    off_limits_texture: Option<String>,
    crafting_texture: Option<String>,
    trading_texture: Option<String>,
}

#[derive(Deserialize)]
struct Level {
    #[serde(rename = "Data")]
    data: LevelData,
}

#[derive(Deserialize)]
struct LevelData {
    spawn: Option<Spawn>,
    #[serde(rename = "SpawnX")]
    x: Option<i32>,
    #[serde(rename = "SpawnZ")]
    z: Option<i32>,
}

#[derive(Deserialize)]
struct Spawn {
    pos: IntArray,
    dimension: String,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct Chunk {
    #[serde(rename = "xPos")]
    x: i32,
    #[serde(rename = "zPos")]
    z: i32,
    sections: Vec<Section>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct Section {
    #[serde(rename = "Y")]
    y: i8,
    block_states: Option<BlockStates>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct BlockStates {
    palette: Vec<Block>,
    data: Option<LongArray>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
#[serde(from = "PaletteEntry")]
struct Block {
    #[serde(rename = "Name")]
    name: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PaletteEntry {
    Plain(String),
    State {
        #[serde(rename = "Name", alias = "id", alias = "")]
        id: String,
    },
}

impl From<PaletteEntry> for Block {
    fn from(entry: PaletteEntry) -> Self {
        let (PaletteEntry::Plain(name) | PaletteEntry::State { id: name }) = entry;
        Self { name }
    }
}

pub(super) fn descend(root: &Dir, relative: &str) -> Result<Option<Dir>, String> {
    let path = Path::new(relative);
    if managed_fs::inspect(root, path)
        .map_err(|_| "map_directory_unreadable")?
        .is_none()
    {
        return Ok(None);
    }
    managed_fs::directory(root, path, false)
        .map(Some)
        .map_err(|_| "map_directory_unreadable".into())
}

pub(super) fn open(root: &Dir, path: &Path) -> Result<Option<File>, String> {
    if managed_fs::inspect(root, path)
        .map_err(|_| "map_file_unreadable")?
        .is_none()
    {
        return Ok(None);
    }
    managed_fs::read_file(root, path)
        .map(Some)
        .map_err(|_| "map_file_unreadable".into())
}

pub(super) fn decode<T: serde::de::DeserializeOwned>(source: impl Read) -> Result<T, String> {
    let mut bytes = Vec::new();
    source
        .take(NBT_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "map_compression_invalid")?;
    if bytes.len() as u64 > NBT_LIMIT {
        return Err("map_nbt_oversized".into());
    }
    fastnbt::from_bytes_with_opts(&bytes, fastnbt::DeOpts::new().max_seq_len(65536))
        .map_err(|_| "map_nbt_invalid".into())
}

fn center(level: LevelData) -> Result<(i32, i32), String> {
    if let Some(spawn) = level.spawn {
        if spawn.dimension == "minecraft:overworld"
            && let [x, _, z] = &spawn.pos[..]
        {
            return Ok((*x, *z));
        }
        return Err("map_overworld_spawn_unavailable".into());
    }
    level
        .x
        .zip(level.z)
        .ok_or_else(|| "map_spawn_unavailable".into())
}

pub fn load(
    paths: &LauncherPaths,
    id: &str,
    base: Option<[i32; 2]>,
) -> Result<Option<Preview>, String> {
    super::checked_id(id)?;
    let root = managed_fs::root(&paths.root()).map_err(|_| "map_directory_unreadable")?;
    let Some(server) = descend(&root, &format!("hosted-servers/{id}"))? else {
        return Ok(None);
    };
    let manifest = open(&server, Path::new(super::MANIFEST))?.ok_or("map_manifest_missing")?;
    let mut bytes = Vec::new();
    manifest
        .take(super::MAX_MANIFEST + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "map_manifest_invalid")?;
    if bytes.len() as u64 > super::MAX_MANIFEST {
        return Err("map_manifest_invalid".into());
    }
    let version = super::decode_manifest(&bytes, id)
        .map_err(|_| "map_manifest_invalid")?
        .mc_version;
    let Some(world) = descend(&server, "world")? else {
        return Ok(None);
    };
    let Some(file) = open(&world, Path::new("level.dat"))? else {
        return Ok(None);
    };
    let (x, z) = match base {
        Some([x, z]) if x.unsigned_abs() <= 30_000_000 && z.unsigned_abs() <= 30_000_000 => (x, z),
        Some(_) => return Err("map_base_invalid".into()),
        None => center(decode::<Level>(GzDecoder::new(file))?.data)?,
    };
    let regions = match descend(&world, "dimensions/minecraft/overworld/region")? {
        Some(regions) => regions,
        None => match descend(&world, "region")? {
            Some(regions) => regions,
            None => return Ok(None),
        },
    };
    let mut preview = render(&regions, x, z)?;
    if let Some(map) = &mut preview {
        match player_textures(paths, &version) {
            Ok([normal, outside, distant, crafting, trading]) => {
                map.player_texture = normal;
                map.off_map_texture = outside;
                map.off_limits_texture = distant;
                map.crafting_texture = crafting;
                map.trading_texture = trading;
            }
            Err(error) => log::warn!("[map] Player texture unavailable: {error}"),
        }
    }
    Ok(preview)
}

fn player_textures(paths: &LauncherPaths, version: &str) -> Result<[Option<String>; 5], String> {
    super::super::groups::validate_version(version)?;
    let root = managed_fs::root(&paths.versions()).map_err(|_| "map_versions_unavailable")?;
    let Some(file) = open(&root, Path::new(&format!("{version}/{version}.jar")))? else {
        return Ok([None, None, None, None, None]);
    };
    if file.metadata().map_err(|_| "map_jar_unreadable")?.len() > 128 * 1024 * 1024 {
        return Err("map_jar_oversized".into());
    }
    let mut jar = zip::ZipArchive::new(file).map_err(|_| "map_jar_invalid")?;
    let mut load = |name: &str| match jar.by_name(&format!("assets/minecraft/textures/{name}.png"))
    {
        Ok(entry) => texture_url(entry).map(Some),
        Err(zip::result::ZipError::FileNotFound) => Ok(None),
        Err(_) => Err("map_texture_unreadable".into()),
    };
    Ok([
        load("map/decorations/player")?,
        load("map/decorations/player_off_map")?,
        load("map/decorations/player_off_limits")?,
        load("block/crafting_table_front")
            .inspect_err(|e| log::warn!("[map] crafting: {e}"))
            .ok()
            .flatten(),
        load("item/emerald")
            .inspect_err(|e| log::warn!("[map] trading: {e}"))
            .ok()
            .flatten(),
    ])
}

fn texture_url(source: impl Read) -> Result<String, String> {
    use base64::Engine;
    let mut bytes = Vec::new();
    source
        .take(65537)
        .read_to_end(&mut bytes)
        .map_err(|_| "map_texture_unreadable")?;
    if bytes.len() > 65536 {
        return Err("map_texture_oversized".into());
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
    decoder.set_limits(png::Limits { bytes: 1024 * 1024 });
    let mut reader = decoder.read_info().map_err(|_| "map_texture_invalid")?;
    let info = reader.info();
    if info.width != info.height
        || !(1..=64).contains(&info.width)
        || info.animation_control.is_some()
    {
        return Err("map_texture_dimensions".into());
    }
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("map_texture_invalid")?];
    reader
        .next_frame(&mut pixels)
        .map_err(|_| "map_texture_invalid")?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

#[test]
fn marker_texture_accepts_a_small_png() -> Result<(), Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 8, 8);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&[255; 256])?;
    }
    assert!(texture_url(&bytes[..])?.starts_with("data:image/png;base64,"));
    Ok(())
}

#[test]
fn marker_texture_rejects_non_png_and_oversized_data() {
    assert!(texture_url(&b"invalid"[..]).is_err());
    assert_eq!(
        texture_url(std::io::repeat(0)).err().as_deref(),
        Some("map_texture_oversized")
    );
}

fn read_chunk(file: &mut File, x: i32, z: i32) -> Result<Option<Chunk>, String> {
    let index = x.rem_euclid(32) as u64 + z.rem_euclid(32) as u64 * 32;
    let mut location = [0u8; 4];
    let len = file.metadata().map_err(|_| "map_region_unreadable")?.len();
    if len < 2 * SECTOR {
        return Err("map_region_invalid".into());
    }
    file.seek(SeekFrom::Start(index * 4))
        .and_then(|_| file.read_exact(&mut location))
        .map_err(|_| "map_region_unreadable")?;
    let location = u32::from_be_bytes(location);
    if location == 0 {
        return Ok(None);
    }
    let offset = u64::from(location >> 8) * SECTOR;
    let capacity = u64::from(location & 255) * SECTOR;
    if offset < 2 * SECTOR || capacity == 0 || offset + capacity > len {
        return Err("map_region_invalid".into());
    }
    let mut header = [0; 5];
    file.seek(SeekFrom::Start(offset))
        .and_then(|_| file.read_exact(&mut header))
        .map_err(|_| "map_chunk_unreadable")?;
    let size = u64::from(u32::from_be_bytes([
        header[0], header[1], header[2], header[3],
    ]));
    if size <= 1 || size + 4 > capacity {
        return Err("map_chunk_invalid".into());
    }
    let mut payload = vec![0; (size - 1) as usize];
    file.read_exact(&mut payload)
        .map_err(|_| "map_chunk_unreadable")?;
    let chunk: Chunk = match header[4] {
        1 => decode(GzDecoder::new(payload.as_slice()))?,
        2 => decode(ZlibDecoder::new(payload.as_slice()))?,
        3 => decode(payload.as_slice())?,
        _ => return Err("map_chunk_compression_unsupported".into()),
    };
    if chunk.x != x || chunk.z != z || chunk.sections.len() > 64 {
        return Err("map_chunk_invalid".into());
    }
    Ok(Some(chunk))
}

fn palette_index(states: &BlockStates, index: usize) -> Option<usize> {
    match states.palette.len() {
        0 => return None,
        1 => return Some(0),
        2..=4096 => {}
        _ => return None,
    }
    let bits = (usize::BITS - (states.palette.len() - 1).leading_zeros()).max(4) as usize;
    let per_word = 64 / bits;
    let word = *states.data.as_ref()?.get(index / per_word)? as u64;
    Some(((word >> ((index % per_word) * bits)) as usize) & ((1 << bits) - 1))
}

fn material(name: &str) -> Option<u32> {
    let name = name.strip_prefix("minecraft:").map_or(name, |value| value);
    Some(match name {
        "air" | "cave_air" | "void_air" | "short_grass" | "tall_grass" => return None,
        "water" | "seagrass" | "tall_seagrass" | "kelp" | "kelp_plant" => 0x527c98,
        "lava" => 0xcc682b,
        "grass_block" | "moss_block" | "fern" | "large_fern" => 0x86a866,
        "snow" | "snow_block" | "powder_snow" => 0xdbe5e0,
        "sand" | "sandstone" => 0xcebd8c,
        "dirt" | "coarse_dirt" | "mud" | "rooted_dirt" => 0x8e735c,
        name if name.contains("leaves") || name.contains("vine") => 0x577c4d,
        name if name.contains("ice") => 0x9bbdcc,
        name if name.contains("log") || name.ends_with("_wood") || name.ends_with("_planks") => {
            0xa48b66
        }
        name if name.contains("brick") || name.contains("terracotta") => 0xaf7863,
        _ => 0x92928a,
    })
}

fn sample(chunk: &Chunk, x: usize, z: usize) -> Option<(i32, u32)> {
    for section in &chunk.sections {
        let Some(states) = &section.block_states else {
            continue;
        };
        if states.palette.len() == 1 {
            if let Some(color) = material(&states.palette[0].name) {
                return Some((i32::from(section.y) * 16 + 15, color));
            }
            continue;
        }
        for y in (0..16).rev() {
            let code = palette_index(states, y * 256 + z * 16 + x)?;
            if let Some(color) = material(&states.palette.get(code)?.name) {
                return Some((i32::from(section.y) * 16 + y as i32, color));
            }
        }
    }
    None
}

fn render(regions: &Dir, x: i32, z: i32) -> Result<Option<Preview>, String> {
    if x.unsigned_abs() > 30_000_000 || z.unsigned_abs() > 30_000_000 {
        return Err("map_spawn_invalid".into());
    }
    let mut files = HashMap::new();
    let mut samples = vec![None; WIDTH * HEIGHT];
    let base_x = x - (WIDTH * STEP / 2) as i32;
    let base_z = z - (HEIGHT * STEP / 2) as i32;
    for cz in base_z.div_euclid(16)..=(base_z + (HEIGHT * STEP - 1) as i32).div_euclid(16) {
        for cx in base_x.div_euclid(16)..=(base_x + (WIDTH * STEP - 1) as i32).div_euclid(16) {
            let (rx, rz) = (cx.div_euclid(32), cz.div_euclid(32));
            let file = match files.entry((rx, rz)) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(open(regions, Path::new(&format!("r.{rx}.{rz}.mca")))?)
                }
            };
            let Some(file) = file else { continue };
            let Some(mut chunk) = read_chunk(file, cx, cz)? else {
                continue;
            };
            chunk.sections.sort_by_key(|s| std::cmp::Reverse(s.y));
            for pz in (cz * 16).max(base_z)..(cz * 16 + 16).min(base_z + (HEIGHT * STEP) as i32) {
                let dz = (pz - base_z) as usize;
                if !dz.is_multiple_of(STEP) {
                    continue;
                }
                for px in (cx * 16).max(base_x)..(cx * 16 + 16).min(base_x + (WIDTH * STEP) as i32)
                {
                    let dx = (px - base_x) as usize;
                    if dx.is_multiple_of(STEP) {
                        samples[dz / STEP * WIDTH + dx / STEP] = sample(
                            &chunk,
                            px.rem_euclid(16) as usize,
                            pz.rem_euclid(16) as usize,
                        );
                    }
                }
            }
        }
    }
    if samples.iter().all(Option::is_none) {
        return Ok(None);
    }
    let colors = samples
        .iter()
        .enumerate()
        .map(|(i, sample)| {
            let Some((y, color)) = *sample else { return 0 };
            let north = i
                .checked_sub(WIDTH)
                .and_then(|j| samples[j])
                .map_or(y, |p| p.0);
            let shade = (y - north).clamp(-4, 4) * 5;
            [16, 8, 0].into_iter().fold(0, |rgb, channel| {
                rgb | (((((color >> channel) & 255) as i32 + shade).clamp(1, 255) as u32)
                    << channel)
            })
        })
        .collect();
    Ok(Some(Preview {
        center_x: x,
        center_z: z,
        step: STEP,
        width: WIDTH,
        height: HEIGHT,
        colors,
        player_texture: None,
        off_map_texture: None,
        off_limits_texture: None,
        crafting_texture: None,
        trading_texture: None,
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "read-only verification against an explicitly selected hosted world"]
    fn local_saved_terrain() -> Result<(), String> {
        let root = std::env::var_os("HIKYOU_MAP_TEST_ROOT").ok_or("missing root")?;
        let id = std::env::var("HIKYOU_MAP_TEST_ID").map_err(|_| "missing id")?;
        let map =
            super::load(&super::LauncherPaths::new(root.into()), &id, None)?.ok_or("no terrain")?;
        assert!(map.colors.iter().any(|&c| c != 0));
        Ok(())
    }
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;

    #[test]
    fn reads_both_modern_nbt_palette_encodings() -> Result<(), String> {
        for (palette, names) in [
            (b"\x08\0\0\0\x01\0\x03air".as_slice(), vec!["air"]),
            (
                b"\x0a\0\0\0\x02\x08\0\0\0\x03air\0\x08\0\x02id\0\x05water\0".as_slice(),
                vec!["air", "water"],
            ),
        ] {
            let mut bytes = b"\x0a\0\0\x09\0\x07palette".to_vec();
            bytes.extend_from_slice(palette);
            bytes.push(0);
            let states: BlockStates = decode(bytes.as_slice())?;
            assert_eq!(
                states
                    .palette
                    .iter()
                    .map(|b| b.name.as_str())
                    .collect::<Vec<_>>(),
                names
            );
        }
        Ok(())
    }

    #[test]
    fn renders_saved_columns_in_their_fixed_positions_without_mutating_the_region()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("r.-1.-1.mca");
        let chunk = Chunk {
            x: -1,
            z: -1,
            sections: vec![Section {
                y: 4,
                block_states: Some(BlockStates {
                    palette: vec![
                        Block {
                            name: "minecraft:grass_block".into(),
                        },
                        Block {
                            name: "minecraft:water".into(),
                        },
                    ],
                    data: Some(LongArray::new(vec![0x1010_1010_1010_1010; 256])),
                }),
            }],
        };
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&fastnbt::to_bytes(&chunk)?)?;
        let payload = encoder.finish()?;
        let mut bytes = vec![0; SECTOR as usize * 3];
        let pos = 1023 * 4;
        bytes[pos..pos + 4].copy_from_slice(&0x201u32.to_be_bytes());
        let offset = SECTOR as usize * 2;
        bytes[offset..offset + 4].copy_from_slice(&((payload.len() + 1) as u32).to_be_bytes());
        bytes[offset + 4] = 2;
        bytes[offset + 5..offset + 5 + payload.len()].copy_from_slice(&payload);
        std::fs::write(&file, &bytes)?;
        let regions = managed_fs::root(temp.path())?;
        let view = render(&regions, -1, 0)?.ok_or("expected saved terrain")?;
        assert_eq!(
            view.colors
                .iter()
                .filter(|&&color| color == 0x527c98)
                .count(),
            64
        );
        assert_eq!(view.colors[23 * WIDTH + 32], 0x527c98);
        assert_eq!(view.colors[24 * WIDTH + 32], 0);
        assert_eq!(std::fs::read(&file)?, bytes);
        bytes[offset + 4] = 255;
        std::fs::write(&file, bytes)?;
        assert_eq!(
            render(&regions, -1, 0).err().as_deref(),
            Some("map_chunk_compression_unsupported")
        );
        Ok(())
    }

    #[test]
    fn empty_region_is_not_fabricated_and_non_overworld_spawn_is_not_projected()
    -> Result<(), String> {
        let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let regions = managed_fs::root(temp.path())?;
        assert!(render(&regions, 0, 0)?.is_none());
        let result = center(LevelData {
            spawn: Some(Spawn {
                pos: IntArray::new(vec![3, 70, -2]),
                dimension: "minecraft:the_nether".into(),
            }),
            x: None,
            z: None,
        });
        assert_eq!(
            result.err().as_deref(),
            Some("map_overworld_spawn_unavailable")
        );
        Ok(())
    }

    #[test]
    fn only_completed_servers_are_read() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        let paths = LauncherPaths::new(temp.path().into());
        let id = uuid::Uuid::new_v4().to_string();
        assert!(load(&paths, &id, None)?.is_none());
        let server = super::super::dir(&paths, &id)?;
        std::fs::create_dir_all(&server)?;
        assert_eq!(
            load(&paths, &id, None).err().as_deref(),
            Some("map_manifest_missing")
        );
        std::fs::write(server.join("server.json"), b"{}")?;
        assert_eq!(
            load(&paths, &id, None).err().as_deref(),
            Some("map_manifest_invalid")
        );
        assert_eq!(
            load(&paths, "../world", None).err().as_deref(),
            Some("invalid_server_id")
        );
        Ok(())
    }
}
