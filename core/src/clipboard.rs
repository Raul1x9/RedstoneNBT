use indexmap::IndexMap;

use crate::codec::{parse_decompressed_nbt, write_uncompressed_nbt};
use crate::error::{NbtError, Result};
use crate::tag::{Compression, Endian, NbtDocument, NbtFormat, TagValue};

/// Represents a copied/cut NBT node (optional name + deep-cloned tag value).
#[derive(Debug, Clone, PartialEq)]
pub struct ClipboardEntry {
    pub name: Option<String>,
    pub value: TagValue,
}

impl ClipboardEntry {
    /// Serializes this clipboard entry as an uncompressed Big-Endian NBT envelope
    /// suitable for storing on an OS clipboard (`application/x-redstone-nbt`).
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut root = IndexMap::new();
        if let Some(ref name) = self.name {
            root.insert("name".to_string(), TagValue::String(name.clone()));
        }
        root.insert("root".to_string(), self.value.clone());

        let doc = NbtDocument {
            root_name: "RedstoneNBTClipboard".to_string(),
            root,
            format: NbtFormat {
                endian: Endian::Big,
                compression: Compression::None,
                bedrock_header: None,
                nameless_root: false,
            },
        };
        write_uncompressed_nbt(&doc)
    }

    /// Deserializes a clipboard envelope previously written by `to_bytes` (or classic NBTExplorer).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let doc = parse_decompressed_nbt(bytes, Compression::None)?;
        let value = doc
            .root
            .get("root")
            .cloned()
            .ok_or_else(|| NbtError::InvalidOperation("Clipboard missing 'root' tag".into()))?;
        let name = match doc.root.get("name") {
            Some(TagValue::String(s)) => Some(s.clone()),
            _ => None,
        };
        Ok(Self { name, value })
    }
}
