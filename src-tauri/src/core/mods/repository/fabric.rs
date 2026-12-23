//! Bounded extraction of optional Fabric metadata from a local mod object.
use super::{FabricMeta, MAX_FABRIC_JSON};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
};

pub(super) fn fabric_metadata(mut file: File) -> FabricMeta {
    read_manifest(&mut file)
        .and_then(|bytes| crate::core::mods::metadata::parse_fabric_metadata(&bytes).ok())
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

fn manifest_header(file: &mut File) -> Option<(Vec<u8>, u64)> {
    let size = file.metadata().ok()?.len();
    let tail_size = size.min(65_557) as usize;
    file.seek(SeekFrom::End(-(tail_size as i64))).ok()?;
    let mut tail = vec![0; tail_size];
    file.read_exact(&mut tail).ok()?;
    let position = tail.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let end = tail.get(position..)?;
    if end.len() < 22 {
        return None;
    }
    let u16_at = |i| u16::from_le_bytes([end[i], end[i + 1]]);
    let u32_at = |i| u32::from_le_bytes([end[i], end[i + 1], end[i + 2], end[i + 3]]);
    let count = u16_at(10);
    let central_size = u64::from(u32_at(12));
    let central_offset = u64::from(u32_at(16));
    if u16_at(4) != 0
        || u16_at(6) != 0
        || u16_at(8) != count
        || count > 4096
        || central_size > 8 * 1024 * 1024
        || central_offset.checked_add(central_size)? > size - tail_size as u64 + position as u64
        || end.len() != 22 + usize::from(u16_at(20))
        || (position >= 20 && &tail[position - 20..position - 16] == b"PK\x06\x07")
    {
        return None;
    }
    file.seek(SeekFrom::Start(central_offset)).ok()?;
    let mut central = vec![0; central_size as usize];
    file.read_exact(&mut central).ok()?;
    let mut offset = 0_usize;
    let mut found: Option<Vec<u8>> = None;
    for _ in 0..count {
        let header = central.get(offset..offset.checked_add(46)?)?;
        if &header[..4] != b"PK\x01\x02" {
            return None;
        }
        let name_len = usize::from(le16(header, 28)?);
        let extra_len = usize::from(le16(header, 30)?);
        let comment_len = usize::from(le16(header, 32)?);
        let length = 46_usize
            .checked_add(name_len)?
            .checked_add(extra_len)?
            .checked_add(comment_len)?;
        let entry = central.get(offset..offset.checked_add(length)?)?;
        if entry.get(46..46 + name_len)? == b"fabric.mod.json" {
            if found.is_some() {
                return None;
            }
            found = Some(entry.to_vec());
        }
        offset = offset.checked_add(length)?;
    }
    if offset != central.len() {
        return None;
    }
    Some((found?, central_offset))
}

fn read_manifest(file: &mut File) -> Option<Vec<u8>> {
    // Rebuild only the validated entry. Do not pass unbounded ZIP64 records to the decoder.
    let (mut header, central_offset) = manifest_header(file)?;
    let compressed_size = u64::from(le32(&header, 20)?);
    if compressed_size > MAX_FABRIC_JSON * 2
        || u64::from(le32(&header, 24)?) > MAX_FABRIC_JSON
        || le16(&header, 8)? & 0x41 != 0
        || le16(&header, 34)? != 0
    {
        return None;
    }
    let local_offset = u64::from(le32(&header, 42)?);
    file.seek(SeekFrom::Start(local_offset)).ok()?;
    let mut local = vec![0; 30];
    file.read_exact(&mut local).ok()?;
    if &local[..4] != b"PK\x03\x04"
        || le16(&local, 6)? != le16(&header, 8)?
        || le16(&local, 8)? != le16(&header, 10)?
    {
        return None;
    }
    let name_len = usize::from(le16(&local, 26)?);
    let extra_len = usize::from(le16(&local, 28)?);
    let length = 30_usize
        .checked_add(name_len)?
        .checked_add(extra_len)?
        .checked_add(compressed_size as usize)?;
    if local_offset.checked_add(length as u64)? > central_offset {
        return None;
    }
    local.resize(length, 0);
    file.read_exact(&mut local[30..]).ok()?;
    if local.get(30..30 + name_len)? != b"fabric.mod.json" {
        return None;
    }
    // Strip untrusted extra fields and comments from the central record.
    let central_name_len = usize::from(le16(&header, 28)?);
    header.truncate(46 + central_name_len);
    header[30..34].fill(0);
    header[42..46].fill(0);
    let start = local.len() as u32;
    let central_len = header.len() as u32;
    local.extend_from_slice(&header);
    local.extend_from_slice(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
    local.extend_from_slice(&central_len.to_le_bytes());
    local.extend_from_slice(&start.to_le_bytes());
    local.extend_from_slice(&[0, 0]);
    let mut archive = zip::ZipArchive::new(io::Cursor::new(local)).ok()?;
    let mut entry = archive.by_name("fabric.mod.json").ok()?;
    if entry.size() > MAX_FABRIC_JSON || entry.is_dir() {
        return None;
    }
    let mut bytes = Vec::new();
    Read::by_ref(&mut entry)
        .take(MAX_FABRIC_JSON + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_FABRIC_JSON {
        return None;
    }
    Some(bytes)
}

fn le16(bytes: &[u8], index: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(index..index.checked_add(2)?)?.try_into().ok()?,
    ))
}

fn le32(bytes: &[u8], index: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(index..index.checked_add(4)?)?.try_into().ok()?,
    ))
}
