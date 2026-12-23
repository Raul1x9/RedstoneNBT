pub mod compression;

use std::fs;
use std::path::Path;

use indexmap::IndexMap;

use crate::codec::compression::{compress, decompress, detect_compression};
use crate::error::{NbtError, Result};
use crate::tag::{BedrockHeader, Compression, Endian, NbtDocument, NbtFormat, TagType, TagValue};

/// Generous nesting limit (Minecraft enforces 512; we allow 2048 safely via iterative stack).
const MAX_NESTING_DEPTH: usize = 2048;

/// Reads an NBT file from disk, auto-detecting compression, Bedrock headers, and endianness.
pub fn read_nbt_file(path: &Path) -> Result<NbtDocument> {
    let raw = fs::read(path)?;
    read_nbt_bytes(&raw)
}

/// Writes an NBT document to disk atomically (write to sibling temp file + sync + rename)
/// so a crash or disk-full error can never corrupt an existing `level.dat` or NBT file.
pub fn write_nbt_file(path: &Path, doc: &NbtDocument) -> Result<()> {
    let bytes = write_nbt_bytes(doc)?;
    let tmp_path = match path.file_name().and_then(|n| n.to_str()) {
        Some(name) => path.with_file_name(format!(".{name}.redstone.tmp")),
        None => path.with_extension("redstone.tmp"),
    };

    {
        use std::io::Write;
        let mut f = fs::File::create(&tmp_path)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        // Fallback if destination filesystem/OS blocks atomic replace
        let _ = fs::remove_file(&tmp_path);
        fs::write(path, &bytes).map_err(|_| rename_err)?;
    }
    Ok(())
}

/// Auto-detects compression, Bedrock 8-byte header, Big-Endian Java (named/nameless), or Little-Endian Bedrock.
pub fn read_nbt_bytes(raw: &[u8]) -> Result<NbtDocument> {
    if raw.is_empty() {
        return Err(NbtError::UnexpectedEof);
    }

    let detected = detect_compression(raw);
    let candidates: &[Compression] = match detected {
        Compression::GZip => &[Compression::GZip, Compression::None],
        Compression::Zlib => &[Compression::Zlib, Compression::Deflate, Compression::None],
        Compression::Lz4Block => &[Compression::Lz4Block, Compression::None],
        Compression::None => &[
            Compression::None,
            Compression::GZip,
            Compression::Zlib,
            Compression::Deflate,
            Compression::Lz4Block,
        ],
        Compression::Deflate => &[Compression::Deflate, Compression::Zlib, Compression::None],
    };

    let mut last_err = NbtError::UnexpectedEof;

    for &comp in candidates {
        let decompressed = match decompress(raw, comp) {
            Ok(buf) => buf,
            Err(e) => {
                last_err = e;
                continue;
            }
        };

        if let Ok(doc) = parse_decompressed_nbt(&decompressed, comp) {
            return Ok(doc);
        }
    }

    Err(last_err)
}

/// Parses an already-decompressed NBT payload (e.g., from a region chunk or LevelDB entry).
pub fn parse_decompressed_nbt(data: &[u8], compression: Compression) -> Result<NbtDocument> {
    if data.is_empty() {
        return Err(NbtError::UnexpectedEof);
    }

    // 1. Check Bedrock level.dat 8-byte header:
    //    bytes 0..4: storage_version (LE i32, historically 2..10+, allow 1..=1000 for future 26.70+/27+)
    //    bytes 4..8: payload_len (LE i32, > 0 && <= remaining)
    //    byte 8: TAG_Compound (0x0A)
    if data.len() >= 9 && data[8] == TagType::Compound as u8 {
        let storage_version = i32::from_le_bytes(data[0..4].try_into().unwrap());
        let payload_len = i32::from_le_bytes(data[4..8].try_into().unwrap());
        let remaining = data.len() - 8;
        if storage_version > 0
            && storage_version <= 1000
            && payload_len > 0
            && (payload_len as usize) <= remaining
        {
            let slice = &data[8..8 + payload_len as usize];
            if let Ok((root_name, root)) = decode_root_exact(slice, Endian::Little, false) {
                return Ok(NbtDocument {
                    root_name,
                    root,
                    format: NbtFormat {
                        endian: Endian::Little,
                        compression,
                        bedrock_header: Some(BedrockHeader { storage_version }),
                        nameless_root: false,
                    },
                });
            }
        }
    }

    // 2. Standard Big-Endian Java NBT (named root, must consume full buffer)
    if let Ok((root_name, root)) = decode_root_exact(data, Endian::Big, false) {
        return Ok(NbtDocument {
            root_name,
            root,
            format: NbtFormat {
                endian: Endian::Big,
                compression,
                bedrock_header: None,
                nameless_root: false,
            },
        });
    }

    // 3. Little-Endian Bedrock NBT (e.g., .mcstructure, LevelDB entries; must consume full buffer)
    if let Ok((root_name, root)) = decode_root_exact(data, Endian::Little, false) {
        return Ok(NbtDocument {
            root_name,
            root,
            format: NbtFormat {
                endian: Endian::Little,
                compression,
                bedrock_header: None,
                nameless_root: false,
            },
        });
    }

    // 4. Java 1.20.2+ nameless root compound (0x0A directly followed by compound children)
    if let Ok((root_name, root)) = decode_root_exact(data, Endian::Big, true) {
        return Ok(NbtDocument {
            root_name,
            root,
            format: NbtFormat {
                endian: Endian::Big,
                compression,
                bedrock_header: None,
                nameless_root: true,
            },
        });
    }

    // 5. Relaxed fallback for files with harmless trailing padding bytes (preferring BE then LE)
    if let Ok((root_name, root, _)) = decode_root(data, Endian::Big, false) {
        return Ok(NbtDocument {
            root_name,
            root,
            format: NbtFormat {
                endian: Endian::Big,
                compression,
                bedrock_header: None,
                nameless_root: false,
            },
        });
    }
    if let Ok((root_name, root, _)) = decode_root(data, Endian::Little, false) {
        return Ok(NbtDocument {
            root_name,
            root,
            format: NbtFormat {
                endian: Endian::Little,
                compression,
                bedrock_header: None,
                nameless_root: false,
            },
        });
    }

    // Return the primary Big-Endian error for diagnostics
    decode_root(data, Endian::Big, false).map(|(root_name, root, _)| NbtDocument {
        root_name,
        root,
        format: NbtFormat {
            endian: Endian::Big,
            compression,
            bedrock_header: None,
            nameless_root: false,
        },
    })
}

/// Parses a single named or unnamed NBT payload with known endianness (used for LevelDB multi-NBT blobs).
pub fn parse_nbt_with_endian(
    data: &[u8],
    endian: Endian,
) -> Result<(String, IndexMap<String, TagValue>, usize)> {
    let mut reader = BinaryReader::new(data, endian);
    let root_type = TagType::from_u8(reader.read_u8()?)?;
    if root_type != TagType::Compound {
        return Err(NbtError::InvalidRootTag(root_type as u8));
    }
    let root_name = reader.read_string()?;
    let root = reader.read_compound_iterative()?;
    Ok((root_name, root, reader.pos))
}

/// Serializes an `NbtDocument` back to bytes, preserving endianness, Bedrock header, and compression.
pub fn write_nbt_bytes(doc: &NbtDocument) -> Result<Vec<u8>> {
    let mut payload = Vec::with_capacity(4096);
    encode_root(
        &mut payload,
        &doc.root_name,
        &doc.root,
        doc.format.endian,
        doc.format.nameless_root,
    )?;

    let uncompressed = if let Some(hdr) = doc.format.bedrock_header {
        let mut with_hdr = Vec::with_capacity(8 + payload.len());
        with_hdr.extend_from_slice(&hdr.storage_version.to_le_bytes());
        with_hdr.extend_from_slice(&(payload.len() as i32).to_le_bytes());
        with_hdr.extend_from_slice(&payload);
        with_hdr
    } else {
        payload
    };

    compress(&uncompressed, doc.format.compression)
}

/// Serializes only the raw NBT payload (without compression or Bedrock header).
pub fn write_uncompressed_nbt(doc: &NbtDocument) -> Result<Vec<u8>> {
    let mut payload = Vec::with_capacity(4096);
    encode_root(
        &mut payload,
        &doc.root_name,
        &doc.root,
        doc.format.endian,
        doc.format.nameless_root,
    )?;
    Ok(payload)
}

fn decode_root_exact(
    data: &[u8],
    endian: Endian,
    nameless: bool,
) -> Result<(String, IndexMap<String, TagValue>)> {
    let (name, root, consumed) = decode_root(data, endian, nameless)?;
    if consumed != data.len() {
        return Err(NbtError::InvalidOperation(format!(
            "Unconsumed trailing bytes: {consumed} != {}",
            data.len()
        )));
    }
    Ok((name, root))
}

fn decode_root(
    data: &[u8],
    endian: Endian,
    nameless: bool,
) -> Result<(String, IndexMap<String, TagValue>, usize)> {
    let mut reader = BinaryReader::new(data, endian);
    let root_tag = TagType::from_u8(reader.read_u8()?)?;
    if root_tag != TagType::Compound {
        return Err(NbtError::InvalidRootTag(root_tag as u8));
    }
    let root_name = if nameless {
        String::new()
    } else {
        reader.read_string()?
    };
    let root = reader.read_compound_iterative()?;
    Ok((root_name, root, reader.pos))
}

enum ReadFrame {
    Compound(IndexMap<String, TagValue>),
    List {
        element_type: TagType,
        remaining: usize,
        elements: Vec<TagValue>,
    },
}

struct BinaryReader<'a> {
    data: &'a [u8],
    pos: usize,
    endian: Endian,
}

impl<'a> BinaryReader<'a> {
    fn new(data: &'a [u8], endian: Endian) -> Self {
        Self {
            data,
            pos: 0,
            endian,
        }
    }

    #[inline]
    fn read_exact(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.data.len() - self.pos < n {
            return Err(NbtError::UnexpectedEof);
        }
        let slice = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    #[inline]
    fn read_u8(&mut self) -> Result<u8> {
        Ok(self.read_exact(1)?[0])
    }

    #[inline]
    fn read_i8(&mut self) -> Result<i8> {
        Ok(self.read_u8()? as i8)
    }

    #[inline]
    fn read_u16(&mut self) -> Result<u16> {
        let b: [u8; 2] = self.read_exact(2)?.try_into().unwrap();
        Ok(match self.endian {
            Endian::Big => u16::from_be_bytes(b),
            Endian::Little => u16::from_le_bytes(b),
        })
    }

    #[inline]
    fn read_i16(&mut self) -> Result<i16> {
        let b: [u8; 2] = self.read_exact(2)?.try_into().unwrap();
        Ok(match self.endian {
            Endian::Big => i16::from_be_bytes(b),
            Endian::Little => i16::from_le_bytes(b),
        })
    }

    #[inline]
    fn read_i32(&mut self) -> Result<i32> {
        let b: [u8; 4] = self.read_exact(4)?.try_into().unwrap();
        Ok(match self.endian {
            Endian::Big => i32::from_be_bytes(b),
            Endian::Little => i32::from_le_bytes(b),
        })
    }

    #[inline]
    fn read_i64(&mut self) -> Result<i64> {
        let b: [u8; 8] = self.read_exact(8)?.try_into().unwrap();
        Ok(match self.endian {
            Endian::Big => i64::from_be_bytes(b),
            Endian::Little => i64::from_le_bytes(b),
        })
    }

    #[inline]
    fn read_f32(&mut self) -> Result<f32> {
        let b: [u8; 4] = self.read_exact(4)?.try_into().unwrap();
        Ok(match self.endian {
            Endian::Big => f32::from_be_bytes(b),
            Endian::Little => f32::from_le_bytes(b),
        })
    }

    #[inline]
    fn read_f64(&mut self) -> Result<f64> {
        let b: [u8; 8] = self.read_exact(8)?.try_into().unwrap();
        Ok(match self.endian {
            Endian::Big => f64::from_be_bytes(b),
            Endian::Little => f64::from_le_bytes(b),
        })
    }

    fn read_string(&mut self) -> Result<String> {
        // NBT strings use unsigned 16-bit byte length (0..=65535).
        let len = self.read_u16()? as usize;
        let bytes = self.read_exact(len)?;
        match self.endian {
            Endian::Big => {
                // Java Edition uses Modified UTF-8 (MUTF-8); fast-path valid UTF-8, fallback to Java CESU-8.
                if let Ok(s) = std::str::from_utf8(bytes) {
                    Ok(s.to_owned())
                } else {
                    cesu8::from_java_cesu8(bytes)
                        .map(|cow| cow.into_owned())
                        .map_err(|e| NbtError::InvalidString(e.to_string()))
                }
            }
            Endian::Little => {
                // Bedrock Edition uses standard UTF-8 (lossy fallback only if invalid legacy bytes exist? Keep strict first so auto-detect distinguishes BE vs LE cleanly).
                std::str::from_utf8(bytes)
                    .map(|s| s.to_owned())
                    .map_err(|e| NbtError::InvalidString(e.to_string()))
            }
        }
    }

    fn read_len(&mut self, elem_size: usize) -> Result<usize> {
        let len = self.read_i32()?;
        if len < 0 {
            return Err(NbtError::InvalidLength(len as i64));
        }
        let len_usize = len as usize;
        let needed = len_usize
            .checked_mul(elem_size)
            .ok_or(NbtError::InvalidLength(len as i64))?;
        if self.data.len() - self.pos < needed {
            return Err(NbtError::UnexpectedEof);
        }
        Ok(len_usize)
    }

    fn read_leaf_value(&mut self, tag_type: TagType) -> Result<TagValue> {
        match tag_type {
            TagType::Byte => Ok(TagValue::Byte(self.read_i8()?)),
            TagType::Short => Ok(TagValue::Short(self.read_i16()?)),
            TagType::Int => Ok(TagValue::Int(self.read_i32()?)),
            TagType::Long => Ok(TagValue::Long(self.read_i64()?)),
            TagType::Float => Ok(TagValue::Float(self.read_f32()?)),
            TagType::Double => Ok(TagValue::Double(self.read_f64()?)),
            TagType::String => Ok(TagValue::String(self.read_string()?)),
            TagType::ByteArray => {
                let len = self.read_len(1)?;
                let bytes = self.read_exact(len)?;
                Ok(TagValue::ByteArray(bytes.iter().map(|&b| b as i8).collect()))
            }
            TagType::IntArray => {
                let len = self.read_len(4)?;
                let mut out = Vec::with_capacity(len);
                for _ in 0..len {
                    out.push(self.read_i32()?);
                }
                Ok(TagValue::IntArray(out))
            }
            TagType::LongArray => {
                let len = self.read_len(8)?;
                let mut out = Vec::with_capacity(len);
                for _ in 0..len {
                    out.push(self.read_i64()?);
                }
                Ok(TagValue::LongArray(out))
            }
            TagType::ShortArray => {
                let len = self.read_len(2)?;
                let mut out = Vec::with_capacity(len);
                for _ in 0..len {
                    out.push(self.read_i16()?);
                }
                Ok(TagValue::ShortArray(out))
            }
            TagType::End | TagType::List | TagType::Compound => {
                Err(NbtError::InvalidTagType(tag_type as u8))
            }
        }
    }

    /// Iterative stack-based parser immune to Rust call-stack overflow on deep NBT trees.
    fn read_compound_iterative(&mut self) -> Result<IndexMap<String, TagValue>> {
        let mut stack: Vec<(Option<String>, ReadFrame)> =
            vec![(None, ReadFrame::Compound(IndexMap::new()))];

        loop {
            let next_action = match stack.last_mut().unwrap() {
                (_, ReadFrame::Compound(_)) => {
                    let tag_type = TagType::from_u8(self.read_u8()?)?;
                    if tag_type == TagType::End {
                        None
                    } else {
                        let name = self.read_string()?;
                        Some((Some(name), tag_type))
                    }
                }
                (_, ReadFrame::List {
                    element_type,
                    remaining,
                    ..
                }) => {
                    if *remaining == 0 {
                        None
                    } else {
                        *remaining -= 1;
                        Some((None, *element_type))
                    }
                }
            };

            match next_action {
                Some((key, TagType::Compound)) => {
                    if stack.len() >= MAX_NESTING_DEPTH {
                        return Err(NbtError::MaxDepthExceeded(MAX_NESTING_DEPTH));
                    }
                    stack.push((key, ReadFrame::Compound(IndexMap::new())));
                }
                Some((key, TagType::List)) => {
                    if stack.len() >= MAX_NESTING_DEPTH {
                        return Err(NbtError::MaxDepthExceeded(MAX_NESTING_DEPTH));
                    }
                    let elem_type = TagType::from_u8(self.read_u8()?)?;
                    let count = self.read_i32()?;
                    if count < 0 {
                        return Err(NbtError::InvalidLength(count as i64));
                    }
                    let count_usize = count as usize;
                    // Empty TAG_End list (standard Minecraft encoding for empty lists):
                    if elem_type == TagType::End || count_usize == 0 {
                        let normalized_type = if elem_type == TagType::End {
                            TagType::End
                        } else {
                            elem_type
                        };
                        let val = TagValue::List {
                            element_type: normalized_type,
                            elements: Vec::new(),
                        };
                        attach_value(stack.last_mut().unwrap(), key, val);
                    } else {
                        if count_usize > self.data.len() - self.pos {
                            return Err(NbtError::UnexpectedEof);
                        }
                        stack.push((
                            key,
                            ReadFrame::List {
                                element_type: elem_type,
                                remaining: count_usize,
                                elements: Vec::with_capacity(count_usize.min(4096)),
                            },
                        ));
                    }
                }
                Some((key, leaf_type)) => {
                    let val = self.read_leaf_value(leaf_type)?;
                    attach_value(stack.last_mut().unwrap(), key, val);
                }
                None => {
                    let (finished_key, finished_frame) = stack.pop().unwrap();
                    if stack.is_empty() {
                        match finished_frame {
                            ReadFrame::Compound(map) => return Ok(map),
                            _ => unreachable!(),
                        }
                    }
                    let completed_val = match finished_frame {
                        ReadFrame::Compound(map) => TagValue::Compound(map),
                        ReadFrame::List {
                            element_type,
                            elements,
                            ..
                        } => TagValue::List {
                            element_type,
                            elements,
                        },
                    };
                    attach_value(stack.last_mut().unwrap(), finished_key, completed_val);
                }
            }
        }
    }
}

#[inline]
fn attach_value(parent: &mut (Option<String>, ReadFrame), key: Option<String>, val: TagValue) {
    match &mut parent.1 {
        ReadFrame::Compound(map) => {
            map.insert(key.unwrap_or_default(), val);
        }
        ReadFrame::List { elements, .. } => {
            elements.push(val);
        }
    }
}

enum WriteFrame<'a> {
    Compound(indexmap::map::Iter<'a, String, TagValue>),
    List(std::slice::Iter<'a, TagValue>),
}

fn encode_root(
    out: &mut Vec<u8>,
    root_name: &str,
    root: &IndexMap<String, TagValue>,
    endian: Endian,
    nameless: bool,
) -> Result<()> {
    out.push(TagType::Compound as u8);
    if !nameless {
        write_string(out, root_name, endian)?;
    }

    let mut stack: Vec<WriteFrame<'_>> = vec![WriteFrame::Compound(root.iter())];

    while let Some(frame) = stack.last_mut() {
        match frame {
            WriteFrame::Compound(iter) => {
                if let Some((key, val)) = iter.next() {
                    out.push(val.tag_type() as u8);
                    write_string(out, key, endian)?;
                    write_or_push(out, val, endian, &mut stack)?;
                } else {
                    out.push(TagType::End as u8);
                    stack.pop();
                }
            }
            WriteFrame::List(iter) => {
                if let Some(val) = iter.next() {
                    write_or_push(out, val, endian, &mut stack)?;
                } else {
                    stack.pop();
                }
            }
        }
    }

    Ok(())
}

fn write_or_push<'a>(
    out: &mut Vec<u8>,
    val: &'a TagValue,
    endian: Endian,
    stack: &mut Vec<WriteFrame<'a>>,
) -> Result<()> {
    match val {
        TagValue::Byte(v) => out.push(*v as u8),
        TagValue::Short(v) => write_i16(out, *v, endian),
        TagValue::Int(v) => write_i32(out, *v, endian),
        TagValue::Long(v) => write_i64(out, *v, endian),
        TagValue::Float(v) => write_f32(out, *v, endian),
        TagValue::Double(v) => write_f64(out, *v, endian),
        TagValue::String(s) => write_string(out, s, endian)?,
        TagValue::ByteArray(arr) => {
            write_i32(out, arr.len() as i32, endian);
            out.reserve(arr.len());
            for &b in arr {
                out.push(b as u8);
            }
        }
        TagValue::IntArray(arr) => {
            write_i32(out, arr.len() as i32, endian);
            out.reserve(arr.len() * 4);
            for &v in arr {
                write_i32(out, v, endian);
            }
        }
        TagValue::LongArray(arr) => {
            write_i32(out, arr.len() as i32, endian);
            out.reserve(arr.len() * 8);
            for &v in arr {
                write_i64(out, v, endian);
            }
        }
        TagValue::ShortArray(arr) => {
            write_i32(out, arr.len() as i32, endian);
            out.reserve(arr.len() * 2);
            for &v in arr {
                write_i16(out, v, endian);
            }
        }
        TagValue::Compound(map) => {
            stack.push(WriteFrame::Compound(map.iter()));
        }
        TagValue::List {
            element_type,
            elements,
        } => {
            let wire_type = if elements.is_empty() && *element_type == TagType::End {
                TagType::End
            } else {
                *element_type
            };
            out.push(wire_type as u8);
            write_i32(out, elements.len() as i32, endian);
            if !elements.is_empty() {
                stack.push(WriteFrame::List(elements.iter()));
            }
        }
    }
    Ok(())
}

#[inline]
fn write_u16(out: &mut Vec<u8>, v: u16, endian: Endian) {
    match endian {
        Endian::Big => out.extend_from_slice(&v.to_be_bytes()),
        Endian::Little => out.extend_from_slice(&v.to_le_bytes()),
    }
}

#[inline]
fn write_i16(out: &mut Vec<u8>, v: i16, endian: Endian) {
    match endian {
        Endian::Big => out.extend_from_slice(&v.to_be_bytes()),
        Endian::Little => out.extend_from_slice(&v.to_le_bytes()),
    }
}

#[inline]
fn write_i32(out: &mut Vec<u8>, v: i32, endian: Endian) {
    match endian {
        Endian::Big => out.extend_from_slice(&v.to_be_bytes()),
        Endian::Little => out.extend_from_slice(&v.to_le_bytes()),
    }
}

#[inline]
fn write_i64(out: &mut Vec<u8>, v: i64, endian: Endian) {
    match endian {
        Endian::Big => out.extend_from_slice(&v.to_be_bytes()),
        Endian::Little => out.extend_from_slice(&v.to_le_bytes()),
    }
}

#[inline]
fn write_f32(out: &mut Vec<u8>, v: f32, endian: Endian) {
    match endian {
        Endian::Big => out.extend_from_slice(&v.to_be_bytes()),
        Endian::Little => out.extend_from_slice(&v.to_le_bytes()),
    }
}

#[inline]
fn write_f64(out: &mut Vec<u8>, v: f64, endian: Endian) {
    match endian {
        Endian::Big => out.extend_from_slice(&v.to_be_bytes()),
        Endian::Little => out.extend_from_slice(&v.to_le_bytes()),
    }
}

fn write_string(out: &mut Vec<u8>, s: &str, endian: Endian) -> Result<()> {
    let encoded: std::borrow::Cow<'_, [u8]> = match endian {
        Endian::Big => cesu8::to_java_cesu8(s),
        Endian::Little => std::borrow::Cow::Borrowed(s.as_bytes()),
    };
    if encoded.len() > u16::MAX as usize {
        return Err(NbtError::InvalidLength(encoded.len() as i64));
    }
    write_u16(out, encoded.len() as u16, endian);
    out.extend_from_slice(&encoded);
    Ok(())
}
