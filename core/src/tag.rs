use indexmap::IndexMap;
use std::fmt;

use crate::error::{NbtError, Result};

/// Standard + modded NBT tag type IDs (0..=13).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TagType {
    End = 0,
    Byte = 1,
    Short = 2,
    Int = 3,
    Long = 4,
    Float = 5,
    Double = 6,
    ByteArray = 7,
    String = 8,
    List = 9,
    Compound = 10,
    IntArray = 11,
    LongArray = 12,
    /// Non-standard modded NBT tag supported by classic NBTExplorer / Substrate.
    ShortArray = 13,
}

impl TagType {
    pub fn from_u8(id: u8) -> Result<Self> {
        match id {
            0 => Ok(Self::End),
            1 => Ok(Self::Byte),
            2 => Ok(Self::Short),
            3 => Ok(Self::Int),
            4 => Ok(Self::Long),
            5 => Ok(Self::Float),
            6 => Ok(Self::Double),
            7 => Ok(Self::ByteArray),
            8 => Ok(Self::String),
            9 => Ok(Self::List),
            10 => Ok(Self::Compound),
            11 => Ok(Self::IntArray),
            12 => Ok(Self::LongArray),
            13 => Ok(Self::ShortArray),
            other => Err(NbtError::InvalidTagType(other)),
        }
    }

    pub fn is_scalar(self) -> bool {
        matches!(
            self,
            Self::Byte
                | Self::Short
                | Self::Int
                | Self::Long
                | Self::Float
                | Self::Double
                | Self::String
        )
    }

    pub fn is_array(self) -> bool {
        matches!(
            self,
            Self::ByteArray | Self::IntArray | Self::LongArray | Self::ShortArray
        )
    }

    pub fn is_container(self) -> bool {
        matches!(self, Self::Compound | Self::List)
    }

    /// NBTExplorer container-first sort bucket:
    /// Compounds (0) -> Lists (1) -> Scalars (2) -> Arrays (3).
    pub fn container_sort_order(self) -> u8 {
        match self {
            Self::Compound => 0,
            Self::List => 1,
            Self::Byte
            | Self::Short
            | Self::Int
            | Self::Long
            | Self::Float
            | Self::Double
            | Self::String => 2,
            _ => 3,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::End => "TAG_END",
            Self::Byte => "TAG_BYTE",
            Self::Short => "TAG_SHORT",
            Self::Int => "TAG_INT",
            Self::Long => "TAG_LONG",
            Self::Float => "TAG_FLOAT",
            Self::Double => "TAG_DOUBLE",
            Self::ByteArray => "TAG_BYTE_ARRAY",
            Self::String => "TAG_STRING",
            Self::List => "TAG_LIST",
            Self::Compound => "TAG_COMPOUND",
            Self::IntArray => "TAG_INT_ARRAY",
            Self::LongArray => "TAG_LONG_ARRAY",
            Self::ShortArray => "TAG_SHORT_ARRAY",
        }
    }
}

impl fmt::Display for TagType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

/// Byte order of an NBT binary stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endian {
    /// Minecraft: Java Edition (Indev/Alpha/Beta through 26.4.1+).
    Big,
    /// Minecraft: Bedrock Edition (Pocket Edition through 26.70/26.71+).
    Little,
}

/// Compression wrapper around an NBT payload or chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    None,
    GZip,
    Zlib,
    Deflate,
    /// Minecraft Java 1.20.5+ (24w04a+) `lz4-java` LZ4Block stream (region compression type 4).
    Lz4Block,
}

/// 8-byte header prepended to Minecraft Bedrock `level.dat` and `level.dat_old` files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BedrockHeader {
    /// Storage version (e.g. 2, 3, 4, 8, 9, 10+ across PE → Bedrock 26.70/26.71).
    pub storage_version: i32,
}

/// Metadata describing how an NBT document was read so it can be written back losslessly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NbtFormat {
    pub endian: Endian,
    pub compression: Compression,
    pub bedrock_header: Option<BedrockHeader>,
    /// True for Java 1.20.2+ network/nameless root compounds (0x0A followed directly by payload).
    pub nameless_root: bool,
}

impl Default for NbtFormat {
    fn default() -> Self {
        Self {
            endian: Endian::Big,
            compression: Compression::GZip,
            bedrock_header: None,
            nameless_root: false,
        }
    }
}

/// An NBT tag payload value.
#[derive(Debug, Clone, PartialEq)]
pub enum TagValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    String(String),
    List {
        element_type: TagType,
        elements: Vec<TagValue>,
    },
    /// Ordered key-value map preserving original file order (`TagSortMode::FileOrder`).
    Compound(IndexMap<String, TagValue>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
    ShortArray(Vec<i16>),
}

impl TagValue {
    pub fn tag_type(&self) -> TagType {
        match self {
            Self::Byte(_) => TagType::Byte,
            Self::Short(_) => TagType::Short,
            Self::Int(_) => TagType::Int,
            Self::Long(_) => TagType::Long,
            Self::Float(_) => TagType::Float,
            Self::Double(_) => TagType::Double,
            Self::ByteArray(_) => TagType::ByteArray,
            Self::String(_) => TagType::String,
            Self::List { .. } => TagType::List,
            Self::Compound(_) => TagType::Compound,
            Self::IntArray(_) => TagType::IntArray,
            Self::LongArray(_) => TagType::LongArray,
            Self::ShortArray(_) => TagType::ShortArray,
        }
    }

    pub fn default_for(tag_type: TagType) -> Self {
        match tag_type {
            TagType::End | TagType::Byte => Self::Byte(0),
            TagType::Short => Self::Short(0),
            TagType::Int => Self::Int(0),
            TagType::Long => Self::Long(0),
            TagType::Float => Self::Float(0.0),
            TagType::Double => Self::Double(0.0),
            TagType::ByteArray => Self::ByteArray(Vec::new()),
            TagType::String => Self::String(String::new()),
            TagType::List => Self::List {
                element_type: TagType::Compound,
                elements: Vec::new(),
            },
            TagType::Compound => Self::Compound(IndexMap::new()),
            TagType::IntArray => Self::IntArray(Vec::new()),
            TagType::LongArray => Self::LongArray(Vec::new()),
            TagType::ShortArray => Self::ShortArray(Vec::new()),
        }
    }

    /// Formats the value portion for tree display, matching Redstone NBT v1.0.2 conventions.
    pub fn value_display(&self) -> String {
        match self {
            Self::Byte(v) => v.to_string(),
            Self::Short(v) => v.to_string(),
            Self::Int(v) => v.to_string(),
            Self::Long(v) => v.to_string(),
            Self::Float(v) => format_float(*v),
            Self::Double(v) => format_double(*v),
            Self::String(s) => s.clone(),
            Self::ByteArray(a) => format!("{} bytes", a.len()),
            Self::IntArray(a) => format!("{} integers", a.len()),
            Self::LongArray(a) => format!("{} long integers", a.len()),
            Self::ShortArray(a) => format!("{} shorts", a.len()),
            Self::Compound(m) => format_entry_count(m.len()),
            Self::List { elements, .. } => format_entry_count(elements.len()),
        }
    }

    /// Parses and updates a scalar value from user text input (matches inline editor & CreateTagWindow).
    pub fn set_scalar_from_str(&mut self, raw: &str) -> Result<()> {
        let trimmed = raw.trim();
        match self {
            Self::Byte(v) => {
                if let Ok(sb) = trimmed.parse::<i8>() {
                    *v = sb;
                    Ok(())
                } else if let Ok(ub) = trimmed.parse::<u8>() {
                    *v = ub as i8;
                    Ok(())
                } else {
                    Err(NbtError::InvalidValue {
                        tag_type: "TAG_BYTE",
                        input: raw.to_string(),
                    })
                }
            }
            Self::Short(v) => {
                *v = trimmed.parse::<i16>().map_err(|_| NbtError::InvalidValue {
                    tag_type: "TAG_SHORT",
                    input: raw.to_string(),
                })?;
                Ok(())
            }
            Self::Int(v) => {
                *v = trimmed.parse::<i32>().map_err(|_| NbtError::InvalidValue {
                    tag_type: "TAG_INT",
                    input: raw.to_string(),
                })?;
                Ok(())
            }
            Self::Long(v) => {
                *v = trimmed.parse::<i64>().map_err(|_| NbtError::InvalidValue {
                    tag_type: "TAG_LONG",
                    input: raw.to_string(),
                })?;
                Ok(())
            }
            Self::Float(v) => {
                *v = trimmed.parse::<f32>().map_err(|_| NbtError::InvalidValue {
                    tag_type: "TAG_FLOAT",
                    input: raw.to_string(),
                })?;
                Ok(())
            }
            Self::Double(v) => {
                *v = trimmed.parse::<f64>().map_err(|_| NbtError::InvalidValue {
                    tag_type: "TAG_DOUBLE",
                    input: raw.to_string(),
                })?;
                Ok(())
            }
            Self::String(s) => {
                // Preserve exact whitespace for strings (matches .NET inline edit).
                *s = raw.to_string();
                Ok(())
            }
            other => Err(NbtError::InvalidOperation(format!(
                "{} is not a scalar tag",
                other.tag_type()
            ))),
        }
    }

    /// Formats an array tag as comma-separated values for the Array Editor dialog.
    pub fn array_to_edit_string(&self) -> Result<String> {
        match self {
            Self::ByteArray(a) => Ok(a
                .iter()
                .map(|b| (*b as u8).to_string())
                .collect::<Vec<_>>()
                .join(", ")),
            Self::IntArray(a) => Ok(a
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(", ")),
            Self::LongArray(a) => Ok(a
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(", ")),
            Self::ShortArray(a) => Ok(a
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(", ")),
            other => Err(NbtError::InvalidOperation(format!(
                "{} is not an array tag",
                other.tag_type()
            ))),
        }
    }

    /// Parses comma/whitespace-separated values into an array tag (supports `0xNN` hex for ByteArray).
    pub fn set_array_from_str(&mut self, text: &str) -> Result<()> {
        let parts = text
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|p| !p.is_empty());

        match self {
            Self::ByteArray(arr) => {
                let mut out = Vec::new();
                for part in parts {
                    if let Some(hex) = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X")) {
                        let b = u8::from_str_radix(hex, 16).map_err(|_| NbtError::InvalidValue {
                            tag_type: "TAG_BYTE_ARRAY",
                            input: part.to_string(),
                        })?;
                        out.push(b as i8);
                    } else if let Ok(sb) = part.parse::<i8>() {
                        out.push(sb);
                    } else if let Ok(ub) = part.parse::<u8>() {
                        out.push(ub as i8);
                    } else {
                        return Err(NbtError::InvalidValue {
                            tag_type: "TAG_BYTE_ARRAY",
                            input: part.to_string(),
                        });
                    }
                }
                *arr = out;
                Ok(())
            }
            Self::IntArray(arr) => {
                let mut out = Vec::new();
                for part in parts {
                    let val = part.parse::<i32>().map_err(|_| NbtError::InvalidValue {
                        tag_type: "TAG_INT_ARRAY",
                        input: part.to_string(),
                    })?;
                    out.push(val);
                }
                *arr = out;
                Ok(())
            }
            Self::LongArray(arr) => {
                let mut out = Vec::new();
                for part in parts {
                    let val = part.parse::<i64>().map_err(|_| NbtError::InvalidValue {
                        tag_type: "TAG_LONG_ARRAY",
                        input: part.to_string(),
                    })?;
                    out.push(val);
                }
                *arr = out;
                Ok(())
            }
            Self::ShortArray(arr) => {
                let mut out = Vec::new();
                for part in parts {
                    let val = part.parse::<i16>().map_err(|_| NbtError::InvalidValue {
                        tag_type: "TAG_SHORT_ARRAY",
                        input: part.to_string(),
                    })?;
                    out.push(val);
                }
                *arr = out;
                Ok(())
            }
            other => Err(NbtError::InvalidOperation(format!(
                "{} is not an array tag",
                other.tag_type()
            ))),
        }
    }
}

pub fn format_entry_count(count: usize) -> String {
    if count == 1 {
        "1 entry".to_string()
    } else {
        format!("{count} entries")
    }
}

fn format_float(v: f32) -> String {
    if v.is_nan() {
        "NaN".to_string()
    } else if v.is_infinite() {
        if v.is_sign_positive() {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        }
    } else {
        v.to_string()
    }
}

fn format_double(v: f64) -> String {
    if v.is_nan() {
        "NaN".to_string()
    } else if v.is_infinite() {
        if v.is_sign_positive() {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        }
    } else {
        v.to_string()
    }
}

/// Complete parsed NBT document with its root compound and serialization metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct NbtDocument {
    pub root_name: String,
    pub root: IndexMap<String, TagValue>,
    pub format: NbtFormat,
}

impl NbtDocument {
    pub fn new(root_name: impl Into<String>, format: NbtFormat) -> Self {
        Self {
            root_name: root_name.into(),
            root: IndexMap::new(),
            format,
        }
    }
}
