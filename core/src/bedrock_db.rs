use std::io::{Read, Write};
use std::path::Path;
use std::rc::Rc;

use flate2::read::{DeflateDecoder, ZlibDecoder};
use flate2::write::{DeflateEncoder, ZlibEncoder};
use flate2::Compression as FlateCompression;
use indexmap::IndexMap;
use rusty_leveldb::compressor::{NoneCompressor, SnappyCompressor};
use rusty_leveldb::{Compressor, CompressorId, CompressorList, LdbIterator, Options, Status, StatusCode, DB};

use crate::codec::{parse_nbt_with_endian, write_uncompressed_nbt};
use crate::error::{NbtError, Result};
use crate::tag::{Compression, Endian, NbtDocument, NbtFormat, TagValue};

/// Mojang Bedrock LevelDB compression type 2: Zlib (RFC 1950).
#[derive(Debug, Clone, Copy, Default)]
pub struct BedrockZlibCompressor;

impl CompressorId for BedrockZlibCompressor {
    const ID: u8 = 2;
}

impl Compressor for BedrockZlibCompressor {
    fn encode(&self, block: Vec<u8>) -> rusty_leveldb::Result<Vec<u8>> {
        let mut enc = ZlibEncoder::new(Vec::new(), FlateCompression::default());
        enc.write_all(&block)
            .map_err(|e| Status::new(StatusCode::IOError, &e.to_string()))?;
        enc.finish()
            .map_err(|e| Status::new(StatusCode::IOError, &e.to_string()))
    }

    fn decode(&self, block: Vec<u8>) -> rusty_leveldb::Result<Vec<u8>> {
        let mut dec = ZlibDecoder::new(block.as_slice());
        let mut out = Vec::new();
        dec.read_to_end(&mut out)
            .map_err(|e| Status::new(StatusCode::CompressionError, &e.to_string()))?;
        Ok(out)
    }
}

/// Mojang Bedrock LevelDB compression type 4: Raw Deflate (ZlibRaw, no zlib header).
#[derive(Debug, Clone, Copy, Default)]
pub struct BedrockZlibRawCompressor;

impl CompressorId for BedrockZlibRawCompressor {
    const ID: u8 = 4;
}

impl Compressor for BedrockZlibRawCompressor {
    fn encode(&self, block: Vec<u8>) -> rusty_leveldb::Result<Vec<u8>> {
        let mut enc = DeflateEncoder::new(Vec::new(), FlateCompression::default());
        enc.write_all(&block)
            .map_err(|e| Status::new(StatusCode::IOError, &e.to_string()))?;
        enc.finish()
            .map_err(|e| Status::new(StatusCode::IOError, &e.to_string()))
    }

    fn decode(&self, block: Vec<u8>) -> rusty_leveldb::Result<Vec<u8>> {
        let mut dec = DeflateDecoder::new(block.as_slice());
        let mut out = Vec::new();
        dec.read_to_end(&mut out)
            .map_err(|e| Status::new(StatusCode::CompressionError, &e.to_string()))?;
        Ok(out)
    }
}

/// Builds `rusty_leveldb::Options` configured with Mojang Bedrock's compressor table
/// (0=None, 1=Snappy, 2=Zlib, 4=ZlibRaw), compatible from MCPE 0.9 through Bedrock 26.70/26.71+.
pub fn bedrock_db_options(create_if_missing: bool) -> Options {
    let mut compressors = CompressorList::new();
    compressors.set(NoneCompressor);
    compressors.set(SnappyCompressor);
    compressors.set(BedrockZlibCompressor);
    compressors.set(BedrockZlibRawCompressor);

    Options {
        create_if_missing,
        compressor: BedrockZlibRawCompressor::ID,
        compressor_list: Rc::new(compressors),
        ..Options::default()
    }
}

/// Returns true if `path` looks like a Minecraft Bedrock LevelDB `db/` directory.
pub fn is_bedrock_db_dir(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    path.join("CURRENT").is_file()
}

/// Describes one NBT-encoded entry stored inside a Bedrock LevelDB `db/` directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BedrockDbKeyInfo {
    pub raw_key: Vec<u8>,
    pub display_name: String,
    pub path_key: String,
    /// True if the value contains concatenated Little-Endian NBT compounds (e.g., BlockEntities / legacy Entities).
    pub is_multi_compound: bool,
}

/// Opens a Bedrock `db/` directory and lists all keys whose values are Little-Endian NBT compounds.
pub fn list_bedrock_nbt_keys(db_dir: &Path) -> Result<Vec<BedrockDbKeyInfo>> {
    let mut db = DB::open(db_dir, bedrock_db_options(false))
        .map_err(|e| NbtError::LevelDb(format!("Failed to open Bedrock db: {e}")))?;

    let mut iter = db
        .new_iter()
        .map_err(|e| NbtError::LevelDb(format!("Failed to iterate Bedrock db: {e}")))?;

    let mut entries = Vec::new();

    while iter.advance() {
        let Some((key, val)) = iter.current() else {
            continue;
        };
        if is_known_non_nbt_chunk_key(&key) {
            continue;
        }
        if val.is_empty() || val[0] != 0x0A {
            continue;
        }
        // Strict full-buffer structural validation: ensure ENTIRE value parses as 1+ valid LE NBT compounds.
        if let Some(is_multi) = validate_full_bedrock_nbt(&val) {
            let (display_name, path_key) = format_bedrock_key(&key);
            entries.push(BedrockDbKeyInfo {
                raw_key: key.to_vec(),
                display_name,
                path_key,
                is_multi_compound: is_multi,
            });
        }
    }

    entries.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    Ok(entries)
}

/// Reads a single Bedrock LevelDB key as an `NbtDocument`.
/// If the value contains multiple concatenated compounds (e.g. chunk BlockEntities),
/// they are wrapped in a synthetic root compound keyed `"Entry 0"`, `"Entry 1"`, ...
pub fn read_bedrock_db_entry(db_dir: &Path, raw_key: &[u8]) -> Result<(NbtDocument, bool)> {
    let mut db = DB::open(db_dir, bedrock_db_options(false))
        .map_err(|e| NbtError::LevelDb(format!("Failed to open Bedrock db: {e}")))?;

    let val = db
        .get(raw_key)
        .ok_or_else(|| NbtError::LevelDb("Key not found in Bedrock db".to_string()))?;

    parse_bedrock_value(&val)
}

/// Opens a Bedrock `db/` ONCE and streams every valid NBT entry to `visitor`
/// (avoids reopening LevelDB per key during search).
pub fn for_each_bedrock_nbt_entry<F>(db_dir: &Path, mut visitor: F) -> Result<()>
where
    F: FnMut(&BedrockDbKeyInfo, &NbtDocument) -> bool,
{
    let mut db = DB::open(db_dir, bedrock_db_options(false))
        .map_err(|e| NbtError::LevelDb(format!("Failed to open Bedrock db: {e}")))?;

    let mut iter = db
        .new_iter()
        .map_err(|e| NbtError::LevelDb(format!("Failed to iterate Bedrock db: {e}")))?;

    while iter.advance() {
        let Some((key, val)) = iter.current() else {
            continue;
        };
        if is_known_non_nbt_chunk_key(&key) || val.is_empty() || val[0] != 0x0A {
            continue;
        }
        if let Some(is_multi) = validate_full_bedrock_nbt(&val) {
            if let Ok((doc, _)) = parse_bedrock_value(&val) {
                let (display_name, path_key) = format_bedrock_key(&key);
                let info = BedrockDbKeyInfo {
                    raw_key: key.to_vec(),
                    display_name,
                    path_key,
                    is_multi_compound: is_multi,
                };
                if !visitor(&info, &doc) {
                    break;
                }
            }
        }
    }
    Ok(())
}

/// Writes an `NbtDocument` back into a Bedrock LevelDB key.
pub fn write_bedrock_db_entry(
    db_dir: &Path,
    raw_key: &[u8],
    doc: &NbtDocument,
    is_multi_compound: bool,
) -> Result<()> {
    let bytes = serialize_bedrock_value(doc, is_multi_compound)?;

    let mut db = DB::open(db_dir, bedrock_db_options(false))
        .map_err(|e| NbtError::LevelDb(format!("Failed to open Bedrock db: {e}")))?;

    if is_multi_compound && bytes.is_empty() {
        db.delete(raw_key)
            .map_err(|e| NbtError::LevelDb(format!("Failed to delete empty multi-compound key: {e}")))?;
    } else {
        db.put(raw_key, &bytes)
            .map_err(|e| NbtError::LevelDb(format!("Failed to write key: {e}")))?;
    }
    db.flush()
        .map_err(|e| NbtError::LevelDb(format!("Failed to flush Bedrock db: {e}")))?;
    Ok(())
}

/// Deletes a key from a Bedrock LevelDB database.
pub fn delete_bedrock_db_entry(db_dir: &Path, raw_key: &[u8]) -> Result<()> {
    let mut db = DB::open(db_dir, bedrock_db_options(false))
        .map_err(|e| NbtError::LevelDb(format!("Failed to open Bedrock db: {e}")))?;

    db.delete(raw_key)
        .map_err(|e| NbtError::LevelDb(format!("Failed to delete key: {e}")))?;
    db.flush()
        .map_err(|e| NbtError::LevelDb(format!("Failed to flush Bedrock db: {e}")))?;
    Ok(())
}

/// Filters out known non-NBT binary terrain/biome/version Bedrock chunk keys for speed and safety.
fn is_known_non_nbt_chunk_key(key: &[u8]) -> bool {
    // SubChunk keys: 10 bytes (x, z, 47, y) or 14 bytes (x, z, dim, 47, y)
    if (key.len() == 10 && key[8] == 47) || (key.len() == 14 && key[12] == 47) {
        return true;
    }
    // 9-byte / 13-byte chunk keys whose tag byte is non-NBT terrain/biome/finalized/version data
    if key.len() == 9 || key.len() == 13 {
        let tag = if key.len() == 9 { key[8] } else { key[12] };
        if matches!(tag, 43 | 44 | 45 | 46 | 47 | 48 | 52 | 53 | 54 | 56 | 59 | 61 | 118) {
            return true;
        }
    }
    false
}

/// Verifies that the entire `val` slice consists of 1 or more complete Little-Endian NBT compounds.
/// Returns `Some(is_multi_compound)` if valid, or `None` if trailing garbage or invalid NBT.
fn validate_full_bedrock_nbt(val: &[u8]) -> Option<bool> {
    let mut offset = 0usize;
    let mut count = 0usize;
    while offset < val.len() {
        let (_, _, consumed) = parse_nbt_with_endian(&val[offset..], Endian::Little).ok()?;
        if consumed == 0 {
            return None;
        }
        offset += consumed;
        count += 1;
    }
    (count >= 1).then_some(count > 1)
}

fn parse_bedrock_value(val: &[u8]) -> Result<(NbtDocument, bool)> {
    let (first_name, first_root, consumed) = parse_nbt_with_endian(val, Endian::Little)?;
    let fmt = NbtFormat {
        endian: Endian::Little,
        compression: Compression::None,
        bedrock_header: None,
        nameless_root: false,
    };

    if consumed == val.len() {
        return Ok((
            NbtDocument {
                root_name: first_name,
                root: first_root,
                format: fmt,
            },
            false,
        ));
    }

    // Multiple concatenated compounds (e.g., Bedrock chunk BlockEntities tag 49 or Entities tag 50)
    let mut wrapper = IndexMap::new();
    wrapper.insert("Entry 0".to_string(), TagValue::Compound(first_root));
    let mut offset = consumed;
    let mut idx = 1usize;
    while offset < val.len() {
        let (_, comp, used) = parse_nbt_with_endian(&val[offset..], Endian::Little)?;
        wrapper.insert(format!("Entry {idx}"), TagValue::Compound(comp));
        offset += used;
        idx += 1;
    }

    Ok((
        NbtDocument {
            root_name: String::new(),
            root: wrapper,
            format: fmt,
        },
        true,
    ))
}

fn serialize_bedrock_value(doc: &NbtDocument, is_multi_compound: bool) -> Result<Vec<u8>> {
    let fmt = NbtFormat {
        endian: Endian::Little,
        compression: Compression::None,
        bedrock_header: None,
        nameless_root: false,
    };

    if !is_multi_compound {
        let mut out_doc = doc.clone();
        out_doc.format = fmt;
        return write_uncompressed_nbt(&out_doc);
    }

    let mut out = Vec::new();
    for (_, val) in &doc.root {
        if let TagValue::Compound(map) = val {
            let sub = NbtDocument {
                root_name: String::new(),
                root: map.clone(),
                format: fmt,
            };
            out.extend_from_slice(&write_uncompressed_nbt(&sub)?);
        }
    }
    Ok(out)
}

/// Converts raw Bedrock LevelDB keys into readable labels (chunk keys, actorprefix, players, etc.).
pub fn format_bedrock_key(raw: &[u8]) -> (String, String) {
    // 1. Check `actorprefix` + 8-byte unique actor ID (Bedrock 1.18.30 → 26.70/26.71+)
    if let Some(id_bytes) = raw.strip_prefix(b"actorprefix") {
        if id_bytes.len() == 8 {
            let id = i64::from_le_bytes(id_bytes.try_into().unwrap());
            let label = format!("Actor [{id}]");
            return (label, format!("actorprefix:{id}"));
        }
    }

    // 2. Check printable ASCII string keys (~local_player, scoreboard, map_*, player_server_*, etc.)
    if !raw.is_empty() && raw.iter().all(|&b| (0x20..=0x7E).contains(&b)) {
        let s = String::from_utf8_lossy(raw).into_owned();
        return (s.clone(), s);
    }

    // 3. Check Bedrock chunk keys:
    //    9 bytes:  x(i32 LE) z(i32 LE) tag(u8)  [Overworld]
    //    13 bytes: x(i32 LE) z(i32 LE) dim(i32 LE) tag(u8) [Nether=1, End=2]
    if raw.len() == 9 || raw.len() == 13 {
        let x = i32::from_le_bytes(raw[0..4].try_into().unwrap());
        let z = i32::from_le_bytes(raw[4..8].try_into().unwrap());
        let (dim_label, tag_byte) = if raw.len() == 13 {
            let dim = i32::from_le_bytes(raw[8..12].try_into().unwrap());
            let name = match dim {
                0 => "Overworld",
                1 => "Nether",
                2 => "TheEnd",
                _ => "Dim",
            };
            (format!("{name}({dim}) "), raw[12])
        } else {
            (String::new(), raw[8])
        };

        let tag_name = match tag_byte {
            49 => "BlockEntities",
            50 => "Entities",
            51 => "PendingTicks",
            58 => "RandomTicks",
            other => {
                let hex = hex_encode(raw);
                return (
                    format!("Chunk [{x}, {z}] {dim_label}Tag(0x{other:02X})"),
                    hex,
                );
            }
        };
        let label = format!("Chunk [{x}, {z}] {dim_label}{tag_name}");
        return (label, hex_encode(raw));
    }

    // Fallback: hex representation
    let hex = hex_encode(raw);
    (format!("Key(0x{hex})"), hex)
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}
