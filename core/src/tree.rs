use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use crate::bedrock_db::{
    delete_bedrock_db_entry, is_bedrock_db_dir, list_bedrock_nbt_keys, read_bedrock_db_entry,
    write_bedrock_db_entry,
};
use crate::clipboard::ClipboardEntry;
use crate::codec::{read_nbt_file, write_nbt_file};
use crate::error::{NbtError, Result};
use crate::region::{
    is_cubic_region_filename, is_standard_region_filename, RegionCoords, RegionFile, RegionKind,
};
use crate::sort::{compare_tags, natural_cmp, TagSortMode};
use crate::tag::{
    format_entry_count, Compression, Endian, NbtDocument, NbtFormat, TagType, TagValue,
};

/// Stable opaque node identifier used by all native UIs (Qt6, Swift, WinUI 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u64);

/// High-level node kind for icons, colors, and UI dispatch.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Directory = 0,
    NbtFile = 1,
    RegionFile = 2,
    CubicRegionFile = 3,
    RegionChunk = 4,
    BedrockDb = 5,
    BedrockDbEntry = 6,
    TagByte = 11,
    TagShort = 12,
    TagInt = 13,
    TagLong = 14,
    TagFloat = 15,
    TagDouble = 16,
    TagByteArray = 17,
    TagString = 18,
    TagList = 19,
    TagCompound = 20,
    TagIntArray = 21,
    TagLongArray = 22,
    TagShortArray = 23,
}

impl NodeKind {
    pub fn from_tag_type(t: TagType) -> Self {
        match t {
            TagType::End | TagType::Byte => Self::TagByte,
            TagType::Short => Self::TagShort,
            TagType::Int => Self::TagInt,
            TagType::Long => Self::TagLong,
            TagType::Float => Self::TagFloat,
            TagType::Double => Self::TagDouble,
            TagType::ByteArray => Self::TagByteArray,
            TagType::String => Self::TagString,
            TagType::List => Self::TagList,
            TagType::Compound => Self::TagCompound,
            TagType::IntArray => Self::TagIntArray,
            TagType::LongArray => Self::TagLongArray,
            TagType::ShortArray => Self::TagShortArray,
        }
    }
}

/// Value color bucket matching Redstone NBT's dark theme palette.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueColor {
    Default = 0,   // #E1E4EA
    Number = 1,    // #79C0FF
    String = 2,    // #A8D18D
    Array = 3,     // #D2A8FF
    Container = 4, // #8B949E
}

/// Snapshot of a node's display properties for UI rendering.
#[derive(Debug, Clone)]
pub struct NodeView {
    pub id: NodeId,
    pub parent: Option<NodeId>,
    pub kind: NodeKind,
    pub tag_prefix: String,
    pub value_display: String,
    pub full_display: String,
    pub value_color: ValueColor,
    pub is_scalar: bool,
    pub is_array: bool,
    pub is_container: bool,
    pub has_children_or_expandable: bool,
    pub is_expanded: bool,
    pub is_modified: bool,
}

/// Dynamic toolbar & context-menu enablement flags for a selected node.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NodeCapabilities {
    pub can_edit_value: bool,
    pub can_rename: bool,
    pub can_delete: bool,
    pub can_cut: bool,
    pub can_copy: bool,
    pub can_paste: bool,
    pub can_move_up: bool,
    pub can_move_down: bool,
    pub can_refresh: bool,
    pub can_add_mask: u16, // Bitmask: bit `tag_type as u8` set if TagType can be added
}

impl NodeCapabilities {
    pub fn can_add(&self, tag_type: TagType) -> bool {
        let bit = tag_type as u8;
        bit < 16 && (self.can_add_mask & (1u16 << bit)) != 0
    }
}

/// Recognizes supported standalone NBT file extensions (Java + Bedrock + modded).
pub fn is_supported_nbt_filename(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "dat"
            | "nbt"
            | "schematic"
            | "schem"
            | "litematic"
            | "mcstructure"
            | "dat_mcr"
            | "dat_old"
            | "bpt"
            | "rc"
            | "dump"
            | "raw"
    )
}

#[derive(Debug, Clone)]
pub(crate) enum TagPayload {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    String(String),
    List { element_type: TagType },
    Compound,
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
    ShortArray(Vec<i16>),
}

impl TagPayload {
    pub(crate) fn tag_type(&self) -> TagType {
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
            Self::Compound => TagType::Compound,
            Self::IntArray(_) => TagType::IntArray,
            Self::LongArray(_) => TagType::LongArray,
            Self::ShortArray(_) => TagType::ShortArray,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum NodeData {
    Directory {
        path: PathBuf,
    },
    NbtFile {
        path: PathBuf,
        root_name: String,
        format: NbtFormat,
        entry_count_hint: Option<usize>,
        loaded: bool,
    },
    RegionFile {
        path: PathBuf,
        kind: RegionKind,
        coords: Option<RegionCoords>,
        deleted_chunks: Vec<(usize, usize)>,
        loaded: bool,
    },
    RegionChunk {
        region_path: PathBuf,
        region_kind: RegionKind,
        x: usize,
        z: usize,
        display_name: String,
        root_name: String,
        format: NbtFormat,
        loaded: bool,
    },
    BedrockDb {
        path: PathBuf,
        deleted_keys: Vec<Vec<u8>>,
        loaded: bool,
    },
    BedrockDbEntry {
        db_path: PathBuf,
        raw_key: Vec<u8>,
        display_name: String,
        is_multi_compound: bool,
        root_name: String,
        format: NbtFormat,
        loaded: bool,
    },
    Tag {
        name: Option<String>,
        payload: TagPayload,
        insert_index: usize,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct TreeNode {
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub expanded: bool,
    pub data_modified: bool,
    pub child_modified: bool,
    pub next_insert_index: usize,
    pub data: NodeData,
}

impl TreeNode {
    pub(crate) fn is_modified(&self) -> bool {
        self.data_modified || self.child_modified
    }
}

/// Central document & tree workspace shared by all native UI frontends.
pub struct Workspace {
    next_id: u64,
    pub(crate) nodes: HashMap<NodeId, TreeNode>,
    pub(crate) roots: Vec<NodeId>,
    sort_mode: TagSortMode,
    clipboard: Option<ClipboardEntry>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspace {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            nodes: HashMap::new(),
            roots: Vec::new(),
            sort_mode: TagSortMode::ContainersFirst,
            clipboard: None,
        }
    }

    pub fn sort_mode(&self) -> TagSortMode {
        self.sort_mode
    }

    pub fn roots(&self) -> &[NodeId] {
        &self.roots
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.roots
            .iter()
            .filter_map(|id| self.nodes.get(id))
            .any(|n| n.is_modified())
    }

    pub fn clipboard(&self) -> Option<&ClipboardEntry> {
        self.clipboard.as_ref()
    }

    pub fn set_clipboard(&mut self, entry: Option<ClipboardEntry>) {
        self.clipboard = entry;
    }

    fn alloc_node(&mut self, parent: Option<NodeId>, data: NodeData) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        self.nodes.insert(
            id,
            TreeNode {
                parent,
                children: Vec::new(),
                expanded: false,
                data_modified: false,
                child_modified: false,
                next_insert_index: 0,
                data,
            },
        );
        id
    }

    /// Creates a brand new NBT file on disk and opens it as a root node.
    pub fn create_new_nbt_file(
        &mut self,
        path: &Path,
        compression: Compression,
        root_name: &str,
    ) -> Result<NodeId> {
        let format = NbtFormat {
            endian: Endian::Big,
            compression,
            bedrock_header: None,
            nameless_root: false,
        };
        let doc = NbtDocument::new(root_name, format);
        write_nbt_file(path, &doc)?;

        let id = self.alloc_node(
            None,
            NodeData::NbtFile {
                path: path.to_path_buf(),
                root_name: root_name.to_string(),
                format,
                entry_count_hint: Some(0),
                loaded: true,
            },
        );
        if let Some(n) = self.nodes.get_mut(&id) {
            n.expanded = true;
        }
        self.roots.push(id);
        Ok(id)
    }

    /// Opens a file (NBT, `.mca`/`.mcr`, Cubic Region) or directory (World folder / Bedrock `db/`).
    pub fn open_path(&mut self, path: &Path) -> Result<NodeId> {
        if path.is_dir() {
            return self.open_folder(path);
        }
        self.open_file(path)
    }

    /// Opens an NBT, Anvil/McRegion, or Cubic Region file as a root node.
    pub fn open_file(&mut self, path: &Path) -> Result<NodeId> {
        if !path.is_file() {
            return Err(NbtError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("File not found: {}", path.display()),
            )));
        }

        if is_cubic_region_filename(path) {
            let rf = RegionFile::open(path, RegionKind::Cubic)?;
            let id = self.alloc_node(
                None,
                NodeData::RegionFile {
                    path: path.to_path_buf(),
                    kind: RegionKind::Cubic,
                    coords: rf.coords(),
                    deleted_chunks: Vec::new(),
                    loaded: false,
                },
            );
            self.roots.push(id);
            self.expand_node(id)?;
            return Ok(id);
        }

        if is_standard_region_filename(path) {
            let rf = RegionFile::open(path, RegionKind::Standard)?;
            let id = self.alloc_node(
                None,
                NodeData::RegionFile {
                    path: path.to_path_buf(),
                    kind: RegionKind::Standard,
                    coords: rf.coords(),
                    deleted_chunks: Vec::new(),
                    loaded: false,
                },
            );
            self.roots.push(id);
            self.expand_node(id)?;
            return Ok(id);
        }

        // Parse NBT file upfront to verify validity and get root entry count.
        let doc = read_nbt_file(path)?;
        let id = self.alloc_node(
            None,
            NodeData::NbtFile {
                path: path.to_path_buf(),
                root_name: doc.root_name.clone(),
                format: doc.format,
                entry_count_hint: Some(doc.root.len()),
                loaded: true,
            },
        );
        self.populate_compound_children(id, doc.root);
        if let Some(n) = self.nodes.get_mut(&id) {
            n.expanded = true;
        }
        self.roots.push(id);
        Ok(id)
    }

    /// Opens a directory (Java world folder, Bedrock world folder, or Bedrock `db/` LevelDB directory).
    pub fn open_folder(&mut self, path: &Path) -> Result<NodeId> {
        if !path.is_dir() {
            return Err(NbtError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Directory not found: {}", path.display()),
            )));
        }

        let id = if is_bedrock_db_dir(path) {
            self.alloc_node(
                None,
                NodeData::BedrockDb {
                    path: path.to_path_buf(),
                    deleted_keys: Vec::new(),
                    loaded: false,
                },
            )
        } else {
            self.alloc_node(
                None,
                NodeData::Directory {
                    path: path.to_path_buf(),
                },
            )
        };

        self.roots.push(id);
        self.expand_node(id)?;
        Ok(id)
    }

    /// Closes a root node and frees its entire subtree from the arena.
    pub fn close_root(&mut self, root_id: NodeId) -> Result<()> {
        if let Some(pos) = self.roots.iter().position(|&id| id == root_id) {
            self.roots.remove(pos);
            self.remove_subtree(root_id);
            Ok(())
        } else {
            Err(NbtError::NodeNotFound(root_id.0))
        }
    }

    /// Returns direct child IDs of a node.
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        self.nodes
            .get(&id)
            .map(|n| n.children.as_slice())
            .unwrap_or(&[])
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(&id).and_then(|n| n.parent)
    }

    /// Lazily loads and expands a container node.
    pub fn expand_node(&mut self, id: NodeId) -> Result<()> {
        let data = self
            .nodes
            .get(&id)
            .ok_or(NbtError::NodeNotFound(id.0))?
            .data
            .clone();

        match data {
            NodeData::Directory { path } => {
                if self.nodes[&id].children.is_empty() && !self.nodes[&id].expanded {
                    let mut dirs = Vec::new();
                    let mut files = Vec::new();
                    for entry in fs::read_dir(&path)? {
                        let entry = entry?;
                        let p = entry.path();
                        if p.is_dir() {
                            dirs.push(p);
                        } else if p.is_file() {
                            files.push(p);
                        }
                    }
                    dirs.sort_by(|a, b| {
                        natural_cmp(
                            &a.file_name().unwrap_or_default().to_string_lossy(),
                            &b.file_name().unwrap_or_default().to_string_lossy(),
                        )
                    });
                    files.sort_by(|a, b| {
                        natural_cmp(
                            &a.file_name().unwrap_or_default().to_string_lossy(),
                            &b.file_name().unwrap_or_default().to_string_lossy(),
                        )
                    });

                    let mut child_ids = Vec::new();
                    for d in dirs {
                        let cid = if is_bedrock_db_dir(&d) {
                            self.alloc_node(
                                Some(id),
                                NodeData::BedrockDb {
                                    path: d,
                                    deleted_keys: Vec::new(),
                                    loaded: false,
                                },
                            )
                        } else {
                            self.alloc_node(Some(id), NodeData::Directory { path: d })
                        };
                        child_ids.push(cid);
                    }
                    for f in files {
                        if is_cubic_region_filename(&f) {
                            let coords = f
                                .file_name()
                                .and_then(|s| s.to_str())
                                .and_then(crate::region::parse_cubic_region_coords);
                            let cid = self.alloc_node(
                                Some(id),
                                NodeData::RegionFile {
                                    path: f,
                                    kind: RegionKind::Cubic,
                                    coords,
                                    deleted_chunks: Vec::new(),
                                    loaded: false,
                                },
                            );
                            child_ids.push(cid);
                        } else if is_standard_region_filename(&f) {
                            let coords = f
                                .file_name()
                                .and_then(|s| s.to_str())
                                .and_then(crate::region::parse_standard_region_coords);
                            let cid = self.alloc_node(
                                Some(id),
                                NodeData::RegionFile {
                                    path: f,
                                    kind: RegionKind::Standard,
                                    coords,
                                    deleted_chunks: Vec::new(),
                                    loaded: false,
                                },
                            );
                            child_ids.push(cid);
                        } else if is_supported_nbt_filename(&f) {
                            let cid = self.alloc_node(
                                Some(id),
                                NodeData::NbtFile {
                                    path: f,
                                    root_name: String::new(),
                                    format: NbtFormat::default(),
                                    entry_count_hint: None,
                                    loaded: false,
                                },
                            );
                            child_ids.push(cid);
                        }
                    }
                    self.nodes.get_mut(&id).unwrap().children = child_ids;
                }
            }
            NodeData::NbtFile { path, loaded, .. } => {
                if !loaded {
                    let doc = read_nbt_file(&path)?;
                    let count = doc.root.len();
                    if let Some(node) = self.nodes.get_mut(&id) {
                        if let NodeData::NbtFile {
                            root_name,
                            format,
                            entry_count_hint,
                            loaded,
                            ..
                        } = &mut node.data
                        {
                            *root_name = doc.root_name;
                            *format = doc.format;
                            *entry_count_hint = Some(count);
                            *loaded = true;
                        }
                    }
                    self.populate_compound_children(id, doc.root);
                }
            }
            NodeData::RegionFile {
                path, kind, loaded, ..
            } => {
                if !loaded {
                    let rf = RegionFile::open(&path, kind)?;
                    let chunks = rf.present_chunks();
                    let coords = rf.coords();
                    let mut child_ids = Vec::with_capacity(chunks.len());
                    for (x, z) in chunks {
                        let display_name = rf.chunk_display_name(x, z);
                        let cid = self.alloc_node(
                            Some(id),
                            NodeData::RegionChunk {
                                region_path: path.clone(),
                                region_kind: kind,
                                x,
                                z,
                                display_name,
                                root_name: String::new(),
                                format: NbtFormat {
                                    endian: Endian::Big,
                                    compression: Compression::Zlib,
                                    bedrock_header: None,
                                    nameless_root: false,
                                },
                                loaded: false,
                            },
                        );
                        child_ids.push(cid);
                    }
                    if let Some(node) = self.nodes.get_mut(&id) {
                        node.children = child_ids;
                        if let NodeData::RegionFile {
                            coords: c,
                            loaded: l,
                            ..
                        } = &mut node.data
                        {
                            *c = coords;
                            *l = true;
                        }
                    }
                }
            }
            NodeData::RegionChunk {
                region_path,
                region_kind,
                x,
                z,
                loaded,
                ..
            } => {
                if !loaded {
                    let rf = RegionFile::open(&region_path, region_kind)?;
                    if let Some(doc) = rf.read_chunk(x, z)? {
                        if let Some(node) = self.nodes.get_mut(&id) {
                            if let NodeData::RegionChunk {
                                root_name,
                                format,
                                loaded,
                                ..
                            } = &mut node.data
                            {
                                *root_name = doc.root_name;
                                *format = doc.format;
                                *loaded = true;
                            }
                        }
                        self.populate_compound_children(id, doc.root);
                    }
                }
            }
            NodeData::BedrockDb { path, loaded, .. } => {
                if !loaded {
                    let keys = list_bedrock_nbt_keys(&path)?;
                    let mut child_ids = Vec::with_capacity(keys.len());
                    for info in keys {
                        let cid = self.alloc_node(
                            Some(id),
                            NodeData::BedrockDbEntry {
                                db_path: path.clone(),
                                raw_key: info.raw_key,
                                display_name: info.display_name,
                                is_multi_compound: info.is_multi_compound,
                                root_name: String::new(),
                                format: NbtFormat {
                                    endian: Endian::Little,
                                    compression: Compression::None,
                                    bedrock_header: None,
                                    nameless_root: false,
                                },
                                loaded: false,
                            },
                        );
                        child_ids.push(cid);
                    }
                    if let Some(node) = self.nodes.get_mut(&id) {
                        node.children = child_ids;
                        if let NodeData::BedrockDb { loaded, .. } = &mut node.data {
                            *loaded = true;
                        }
                    }
                }
            }
            NodeData::BedrockDbEntry {
                db_path,
                raw_key,
                loaded,
                ..
            } => {
                if !loaded {
                    let (doc, is_multi) = read_bedrock_db_entry(&db_path, &raw_key)?;
                    if let Some(node) = self.nodes.get_mut(&id) {
                        if let NodeData::BedrockDbEntry {
                            root_name,
                            format,
                            is_multi_compound,
                            loaded,
                            ..
                        } = &mut node.data
                        {
                            *root_name = doc.root_name;
                            *format = doc.format;
                            *is_multi_compound = is_multi;
                            *loaded = true;
                        }
                    }
                    self.populate_compound_children(id, doc.root);
                }
            }
            NodeData::Tag { .. } => {}
        }

        if let Some(node) = self.nodes.get_mut(&id) {
            node.expanded = true;
        }
        Ok(())
    }

    /// Collapses a node. If it is an unmodified lazy-backed container (RegionChunk / NbtFile / BedrockDbEntry),
    /// releases its children from RAM immediately to keep memory usage low.
    pub fn collapse_node(&mut self, id: NodeId) -> Result<()> {
        let Some(node) = self.nodes.get_mut(&id) else {
            return Err(NbtError::NodeNotFound(id.0));
        };
        node.expanded = false;

        let should_release = !node.is_modified()
            && matches!(
                node.data,
                NodeData::RegionChunk { loaded: true, .. }
                    | NodeData::BedrockDbEntry { loaded: true, .. }
            );

        if should_release {
            let children = std::mem::take(&mut node.children);
            match &mut node.data {
                NodeData::RegionChunk { loaded, .. }
                | NodeData::BedrockDbEntry { loaded, .. } => *loaded = false,
                _ => {}
            }
            for cid in children {
                self.remove_subtree(cid);
            }
        }
        Ok(())
    }

    /// Refreshes a node from disk (walking up to the nearest reloadable file/folder/chunk ancestor
    /// if a nested NBT tag is selected, so pressing F5 on a tag never wipes in-memory children!).
    pub fn refresh_node(&mut self, id: NodeId) -> Result<NodeId> {
        let target = self
            .find_reloadable_ancestor(id)
            .ok_or(NbtError::NodeNotFound(id.0))?;

        let was_expanded = self
            .nodes
            .get(&target)
            .ok_or(NbtError::NodeNotFound(target.0))?
            .expanded;

        let children = std::mem::take(&mut self.nodes.get_mut(&target).unwrap().children);
        for cid in children {
            self.remove_subtree(cid);
        }

        if let Some(node) = self.nodes.get_mut(&target) {
            node.expanded = false;
            node.data_modified = false;
            node.child_modified = false;
            node.next_insert_index = 0;
            match &mut node.data {
                NodeData::NbtFile { loaded, .. }
                | NodeData::RegionFile { loaded, .. }
                | NodeData::RegionChunk { loaded, .. }
                | NodeData::BedrockDb { loaded, .. }
                | NodeData::BedrockDbEntry { loaded, .. } => *loaded = false,
                _ => {}
            }
            if let NodeData::RegionFile { deleted_chunks, .. } = &mut node.data {
                deleted_chunks.clear();
            }
            if let NodeData::BedrockDb { deleted_keys, .. } = &mut node.data {
                deleted_keys.clear();
            }
        }
        self.recompute_dirty_ancestors(target);

        if was_expanded {
            self.expand_node(target)?;
        }
        Ok(target)
    }

    /// Recursively expands `target` (or all roots if `None`) up to `max_depth` levels (View -> Expand All).
    pub fn expand_all(&mut self, target: Option<NodeId>, max_depth: usize) -> Result<()> {
        let targets: Vec<NodeId> = match target {
            Some(id) => vec![id],
            None => self.roots.clone(),
        };
        for root in targets {
            self.expand_recursive(root, 0, max_depth)?;
        }
        Ok(())
    }

    fn expand_recursive(&mut self, id: NodeId, depth: usize, max_depth: usize) -> Result<()> {
        if depth > max_depth {
            return Ok(());
        }
        let is_expandable = self
            .node_view(id)
            .map(|v| v.has_children_or_expandable)
            .unwrap_or(false);
        if !is_expandable {
            return Ok(());
        }
        self.expand_node(id)?;
        let kids = self.children(id).to_vec();
        for cid in kids {
            self.expand_recursive(cid, depth + 1, max_depth)?;
        }
        Ok(())
    }

    /// Recursively collapses `target` (or all roots if `None`) (View -> Collapse All).
    pub fn collapse_all(&mut self, target: Option<NodeId>) -> Result<()> {
        let targets: Vec<NodeId> = match target {
            Some(id) => vec![id],
            None => self.roots.clone(),
        };
        for root in targets {
            self.collapse_recursive(root)?;
        }
        Ok(())
    }

    fn collapse_recursive(&mut self, id: NodeId) -> Result<()> {
        let kids = self.children(id).to_vec();
        for cid in kids {
            if self.nodes.contains_key(&cid) {
                self.collapse_recursive(cid)?;
            }
        }
        if self.nodes.contains_key(&id) {
            self.collapse_node(id)?;
        }
        Ok(())
    }

    /// Changes sort mode and re-sorts all loaded compound containers IN PLACE (preserving unsaved edits!).
    pub fn set_sort_mode(&mut self, mode: TagSortMode) {
        self.sort_mode = mode;
        let ids: Vec<NodeId> = self.nodes.keys().copied().collect();
        for id in ids {
            if self.is_named_compound_container(id) {
                self.sort_container_children(id);
            }
        }
    }

    /// Builds a `NodeView` snapshot for UI rendering.
    pub fn node_view(&self, id: NodeId) -> Option<NodeView> {
        let node = self.nodes.get(&id)?;
        let (kind, tag_prefix, value_display, value_color, is_scalar, is_array, is_container, expandable) =
            match &node.data {
                NodeData::Directory { path } => {
                    let name = path
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    (
                        NodeKind::Directory,
                        String::new(),
                        name,
                        ValueColor::Default,
                        false,
                        false,
                        true,
                        true,
                    )
                }
                NodeData::NbtFile {
                    path,
                    root_name,
                    entry_count_hint,
                    loaded,
                    ..
                } => {
                    let fname = path
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    let count = if *loaded {
                        Some(node.children.len())
                    } else {
                        *entry_count_hint
                    };
                    let display = match count {
                        Some(c) if !root_name.is_empty() => {
                            format!("{fname} [{root_name}: {c} entries]")
                        }
                        Some(c) => format!("{fname} [{c} entries]"),
                        None => fname,
                    };
                    (
                        NodeKind::NbtFile,
                        String::new(),
                        display,
                        ValueColor::Default,
                        false,
                        false,
                        true,
                        true,
                    )
                }
                NodeData::RegionFile { path, kind, .. } => {
                    let fname = path
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    let nk = match kind {
                        RegionKind::Standard => NodeKind::RegionFile,
                        RegionKind::Cubic => NodeKind::CubicRegionFile,
                    };
                    (
                        nk,
                        String::new(),
                        fname,
                        ValueColor::Default,
                        false,
                        false,
                        true,
                        true,
                    )
                }
                NodeData::RegionChunk { display_name, .. } => (
                    NodeKind::RegionChunk,
                    String::new(),
                    display_name.clone(),
                    ValueColor::Default,
                    false,
                    false,
                    true,
                    true,
                ),
                NodeData::BedrockDb { path, .. } => {
                    let name = path
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "db".to_string());
                    (
                        NodeKind::BedrockDb,
                        String::new(),
                        format!("{name} [Bedrock LevelDB]"),
                        ValueColor::Default,
                        false,
                        false,
                        true,
                        true,
                    )
                }
                NodeData::BedrockDbEntry { display_name, .. } => (
                    NodeKind::BedrockDbEntry,
                    String::new(),
                    display_name.clone(),
                    ValueColor::Default,
                    false,
                    false,
                    true,
                    true,
                ),
                NodeData::Tag { name, payload, .. } => {
                    let prefix = name
                        .as_ref()
                        .filter(|s| !s.is_empty())
                        .map(|s| format!("{s}: "))
                        .unwrap_or_default();
                    let ttype = payload.tag_type();
                    let nk = NodeKind::from_tag_type(ttype);
                    let (val_disp, color) = match payload {
                        TagPayload::Byte(v) => (v.to_string(), ValueColor::Number),
                        TagPayload::Short(v) => (v.to_string(), ValueColor::Number),
                        TagPayload::Int(v) => (v.to_string(), ValueColor::Number),
                        TagPayload::Long(v) => (v.to_string(), ValueColor::Number),
                        TagPayload::Float(v) => (v.to_string(), ValueColor::Number),
                        TagPayload::Double(v) => (v.to_string(), ValueColor::Number),
                        TagPayload::String(s) => (s.clone(), ValueColor::String),
                        TagPayload::ByteArray(a) => {
                            (format!("{} bytes", a.len()), ValueColor::Array)
                        }
                        TagPayload::IntArray(a) => {
                            (format!("{} integers", a.len()), ValueColor::Array)
                        }
                        TagPayload::LongArray(a) => {
                            (format!("{} long integers", a.len()), ValueColor::Array)
                        }
                        TagPayload::ShortArray(a) => {
                            (format!("{} shorts", a.len()), ValueColor::Array)
                        }
                        TagPayload::Compound | TagPayload::List { .. } => {
                            (format_entry_count(node.children.len()), ValueColor::Container)
                        }
                    };
                    let has_kids = ttype.is_container() && !node.children.is_empty();
                    (
                        nk,
                        prefix,
                        val_disp,
                        color,
                        ttype.is_scalar(),
                        ttype.is_array(),
                        ttype.is_container(),
                        has_kids,
                    )
                }
            };

        let full_display = format!("{tag_prefix}{value_display}");
        Some(NodeView {
            id,
            parent: node.parent,
            kind,
            tag_prefix,
            value_display,
            full_display,
            value_color,
            is_scalar,
            is_array,
            is_container,
            has_children_or_expandable: expandable,
            is_expanded: node.expanded,
            is_modified: node.is_modified(),
        })
    }

    /// Computes dynamic toolbar/menu capabilities for the currently selected node (or None).
    pub fn capabilities(&self, selected: Option<NodeId>) -> NodeCapabilities {
        let mut caps = NodeCapabilities {
            can_refresh: selected.is_some() || !self.roots.is_empty(),
            ..Default::default()
        };

        if let Some(sel) = selected {
            if let Some(node) = self.nodes.get(&sel) {
                match &node.data {
                    NodeData::Tag { payload, .. } => {
                        let tt = payload.tag_type();
                        let parent_is_named = node
                            .parent
                            .map(|p| self.is_named_compound_container(p))
                            .unwrap_or(false);
                        let parent_is_list = node
                            .parent
                            .map(|p| self.is_list_container(p))
                            .unwrap_or(false);

                        caps.can_edit_value = tt.is_scalar() || tt.is_array();
                        caps.can_rename = parent_is_named;
                        caps.can_delete = node.parent.is_some();
                        caps.can_copy = true;
                        caps.can_cut = node.parent.is_some();

                        if parent_is_list {
                            if let Some(pnode) = node.parent.and_then(|p| self.nodes.get(&p)) {
                                if let Some(idx) = pnode.children.iter().position(|&c| c == sel) {
                                    caps.can_move_up = idx > 0;
                                    caps.can_move_down = idx + 1 < pnode.children.len();
                                }
                            }
                        }
                    }
                    NodeData::NbtFile { .. } => {
                        caps.can_rename = true; // Rename root compound name
                    }
                    NodeData::RegionChunk { .. } | NodeData::BedrockDbEntry { .. } => {
                        caps.can_delete = true;
                    }
                    _ => {}
                }
            }
        }

        // Paste check (selected container, or parent container, or single root)
        if let Some(ref clip) = self.clipboard {
            let clip_type = clip.value.tag_type();
            if self.resolve_paste_target(selected, clip_type).is_some() {
                caps.can_paste = true;
            }
        }

        // Tag creation bitmask (matches MainViewModel.GetTargetContainerForNewTag)
        for tag_id in 1u8..=13u8 {
            if let Ok(tt) = TagType::from_u8(tag_id) {
                if self.target_container_for_new_tag(selected, tt).is_some() {
                    caps.can_add_mask |= 1u16 << tag_id;
                }
            }
        }

        caps
    }

    /// Resolves which container node should receive a newly created tag of type `tag_type`.
    pub fn target_container_for_new_tag(
        &self,
        selected: Option<NodeId>,
        tag_type: TagType,
    ) -> Option<NodeId> {
        if tag_type == TagType::End {
            return None;
        }
        if let Some(sel) = selected {
            if self.is_tag_container(sel) {
                return self.container_accepts_tag(sel, tag_type).then_some(sel);
            }
            if let Some(parent) = self.parent(sel) {
                if self.is_tag_container(parent) && self.container_accepts_tag(parent, tag_type) {
                    return Some(parent);
                }
            }
            return None;
        }
        if self.roots.len() == 1 {
            let r = self.roots[0];
            if self.is_tag_container(r) && self.container_accepts_tag(r, tag_type) {
                return Some(r);
            }
        }
        None
    }

    fn resolve_paste_target(
        &self,
        selected: Option<NodeId>,
        tag_type: TagType,
    ) -> Option<NodeId> {
        if let Some(sel) = selected {
            if self.container_accepts_tag(sel, tag_type) {
                return Some(sel);
            }
            if let Some(parent) = self.parent(sel) {
                if self.container_accepts_tag(parent, tag_type) {
                    return Some(parent);
                }
            }
        } else if self.roots.len() == 1 && self.container_accepts_tag(self.roots[0], tag_type) {
            return Some(self.roots[0]);
        }
        None
    }

    /// Returns existing sibling tag names inside a named compound container (for dialog validation).
    pub fn child_names(&self, container_id: NodeId) -> Vec<String> {
        let Some(node) = self.nodes.get(&container_id) else {
            return Vec::new();
        };
        node.children
            .iter()
            .filter_map(|cid| match &self.nodes.get(cid)?.data {
                NodeData::Tag { name: Some(n), .. } => Some(n.clone()),
                _ => None,
            })
            .collect()
    }

    /// Returns whether a container requires names for newly added children (true for Compounds/Files/Chunks, false for Lists).
    pub fn container_requires_name(&self, container_id: NodeId) -> bool {
        self.is_named_compound_container(container_id)
    }

    /// Edits a scalar tag's value in-place from user text (does not mark dirty if unchanged).
    pub fn edit_scalar(&mut self, id: NodeId, new_text: &str) -> Result<bool> {
        let old_val = self.extract_tag_value(id)?;
        let mut new_val = old_val.clone();
        new_val.set_scalar_from_str(new_text)?;
        if new_val == old_val {
            return Ok(false);
        }
        if let Some(node) = self.nodes.get_mut(&id) {
            if let NodeData::Tag { payload, .. } = &mut node.data {
                *payload = tag_value_to_leaf_payload(new_val)?;
            }
            node.data_modified = true;
        }
        self.recompute_dirty_ancestors(id);
        Ok(true)
    }

    /// Returns the editable comma-separated text for an array tag.
    pub fn array_edit_string(&self, id: NodeId) -> Result<String> {
        let val = self.extract_tag_value(id)?;
        val.array_to_edit_string()
    }

    /// Updates an array tag from comma/whitespace-separated text (does not mark dirty if unchanged).
    pub fn edit_array(&mut self, id: NodeId, text: &str) -> Result<bool> {
        let old_val = self.extract_tag_value(id)?;
        let mut new_val = old_val.clone();
        new_val.set_array_from_str(text)?;
        if new_val == old_val {
            return Ok(false);
        }
        if let Some(node) = self.nodes.get_mut(&id) {
            if let NodeData::Tag { payload, .. } = &mut node.data {
                *payload = tag_value_to_leaf_payload(new_val)?;
            }
            node.data_modified = true;
        }
        self.recompute_dirty_ancestors(id);
        Ok(true)
    }

    /// Creates and inserts a new tag into `target_container`.
    pub fn create_tag(
        &mut self,
        target_container: NodeId,
        name: Option<String>,
        value: TagValue,
    ) -> Result<NodeId> {
        // Ensure lazy containers are loaded before mutating
        if !self.is_loaded(target_container) {
            self.expand_node(target_container)?;
        }

        let tag_type = value.tag_type();
        if !self.container_accepts_tag(target_container, tag_type) {
            return Err(NbtError::InvalidOperation(format!(
                "Container cannot accept tag of type {tag_type}"
            )));
        }

        let is_named = self.is_named_compound_container(target_container);
        let final_name = if is_named {
            let trimmed = name.unwrap_or_default().trim().to_string();
            if trimmed.is_empty() {
                return Err(NbtError::InvalidOperation(
                    "Tag name cannot be empty".into(),
                ));
            }
            if self.child_names(target_container).contains(&trimmed) {
                return Err(NbtError::DuplicateTagName(trimmed));
            }
            Some(trimmed)
        } else {
            // If adding to an empty List, update its element_type!
            if let Some(node) = self.nodes.get_mut(&target_container) {
                if node.children.is_empty() {
                    if let NodeData::Tag {
                        payload: TagPayload::List { element_type },
                        ..
                    } = &mut node.data
                    {
                        *element_type = tag_type;
                    }
                }
            }
            None
        };

        let insert_idx = {
            let p = self.nodes.get_mut(&target_container).unwrap();
            let idx = p.next_insert_index;
            p.next_insert_index += 1;
            idx
        };

        let new_id = self.insert_tag_subtree(target_container, final_name, value, insert_idx);
        if let Some(p) = self.nodes.get_mut(&target_container) {
            p.children.push(new_id);
            p.data_modified = true;
            p.expanded = true;
        }
        if is_named {
            self.sort_container_children(target_container);
        }
        self.recompute_dirty_ancestors(target_container);
        Ok(new_id)
    }

    /// Renames a tag inside a Compound/File/Chunk/BedrockDbEntry, or renames an NbtFile's root compound name.
    pub fn rename_node(&mut self, id: NodeId, new_name: &str) -> Result<()> {
        let trimmed = new_name.trim().to_string();

        // Allow renaming NbtFile root name (can be empty) — MUST load file first so saving never overwrites with empty!
        if matches!(self.nodes.get(&id).map(|n| &n.data), Some(NodeData::NbtFile { .. })) {
            if !self.is_loaded(id) {
                self.expand_node(id)?;
            }
            if let Some(node) = self.nodes.get_mut(&id) {
                if let NodeData::NbtFile { root_name, .. } = &mut node.data {
                    if *root_name == trimmed {
                        return Ok(());
                    }
                    *root_name = trimmed;
                }
                node.data_modified = true;
            }
            self.recompute_dirty_ancestors(id);
            return Ok(());
        }

        if trimmed.is_empty() {
            return Err(NbtError::InvalidOperation(
                "Tag name cannot be empty".into(),
            ));
        }

        let parent_id = self
            .parent(id)
            .ok_or_else(|| NbtError::InvalidOperation("Node has no parent".into()))?;
        if !self.is_named_compound_container(parent_id) {
            return Err(NbtError::InvalidOperation(
                "Cannot rename unnamed list item".into(),
            ));
        }

        let current_name = match &self.nodes[&id].data {
            NodeData::Tag { name: Some(n), .. } => n.clone(),
            _ => {
                return Err(NbtError::InvalidOperation(
                    "Node is not a named tag".into(),
                ))
            }
        };

        if current_name == trimmed {
            return Ok(());
        }

        if self.child_names(parent_id).contains(&trimmed) {
            return Err(NbtError::DuplicateTagName(trimmed));
        }

        if let Some(node) = self.nodes.get_mut(&id) {
            if let NodeData::Tag { name, .. } = &mut node.data {
                *name = Some(trimmed);
            }
            node.data_modified = true;
        }
        self.sort_container_children(parent_id);
        self.recompute_dirty_ancestors(parent_id);
        Ok(())
    }

    /// Deletes a tag, queues a region chunk for deletion, or queues a Bedrock DB key for deletion.
    pub fn delete_node(&mut self, id: NodeId) -> Result<()> {
        let parent_id = self
            .parent(id)
            .ok_or_else(|| NbtError::InvalidOperation("Cannot delete root node".into()))?;

        let data = self
            .nodes
            .get(&id)
            .ok_or(NbtError::NodeNotFound(id.0))?
            .data
            .clone();

        match data {
            NodeData::RegionChunk { x, z, .. } => {
                if let Some(pnode) = self.nodes.get_mut(&parent_id) {
                    if let NodeData::RegionFile { deleted_chunks, .. } = &mut pnode.data {
                        if !deleted_chunks.contains(&(x, z)) {
                            deleted_chunks.push((x, z));
                        }
                    }
                    pnode.children.retain(|&c| c != id);
                    pnode.data_modified = true;
                }
                self.remove_subtree(id);
                self.recompute_dirty_ancestors(parent_id);
                Ok(())
            }
            NodeData::BedrockDbEntry { raw_key, .. } => {
                if let Some(pnode) = self.nodes.get_mut(&parent_id) {
                    if let NodeData::BedrockDb { deleted_keys, .. } = &mut pnode.data {
                        if !deleted_keys.contains(&raw_key) {
                            deleted_keys.push(raw_key);
                        }
                    }
                    pnode.children.retain(|&c| c != id);
                    pnode.data_modified = true;
                }
                self.remove_subtree(id);
                self.recompute_dirty_ancestors(parent_id);
                Ok(())
            }
            NodeData::Tag { .. } => {
                if let Some(pnode) = self.nodes.get_mut(&parent_id) {
                    pnode.children.retain(|&c| c != id);
                    pnode.data_modified = true;
                }
                self.remove_subtree(id);
                self.recompute_dirty_ancestors(parent_id);
                Ok(())
            }
            _ => Err(NbtError::InvalidOperation(
                "Selected node cannot be deleted".into(),
            )),
        }
    }

    /// Copies a tag subtree into the workspace clipboard (and returns it so the UI can mirror it to OS clipboard).
    pub fn copy_node(&mut self, id: NodeId) -> Result<ClipboardEntry> {
        let name = match &self
            .nodes
            .get(&id)
            .ok_or(NbtError::NodeNotFound(id.0))?
            .data
        {
            NodeData::Tag { name, .. } => name.clone(),
            _ => {
                return Err(NbtError::InvalidOperation(
                    "Only NBT tags can be copied".into(),
                ))
            }
        };
        let value = self.extract_tag_value(id)?;
        let entry = ClipboardEntry { name, value };
        self.clipboard = Some(entry.clone());
        Ok(entry)
    }

    /// Cuts a tag subtree (copies to clipboard and deletes it).
    pub fn cut_node(&mut self, id: NodeId) -> Result<ClipboardEntry> {
        let entry = self.copy_node(id)?;
        self.delete_node(id)?;
        Ok(entry)
    }

    /// Pastes the clipboard entry into `selected` (or its parent container / single root),
    /// deduplicating names as `<name> (Copy 1)`, `<name> (Copy 2)`, etc.
    pub fn paste_into(&mut self, selected: Option<NodeId>) -> Result<NodeId> {
        let entry = self
            .clipboard
            .clone()
            .ok_or_else(|| NbtError::InvalidOperation("Clipboard is empty".into()))?;

        let target = self
            .resolve_paste_target(selected, entry.value.tag_type())
            .ok_or_else(|| {
                NbtError::InvalidOperation(
                    "Cannot paste into selected node (incompatible container or tag type)".into(),
                )
            })?;

        if !self.is_loaded(target) {
            self.expand_node(target)?;
        }

        let final_name = if self.is_named_compound_container(target) {
            let base = entry
                .name
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "UNNAMED".to_string());
            Some(self.make_unique_name(target, &base))
        } else {
            None
        };

        self.create_tag(target, final_name, entry.value)
    }

    /// Moves a list item up (`delta = -1`) or down (`delta = 1`).
    pub fn move_list_item(&mut self, id: NodeId, delta: isize) -> Result<()> {
        let parent_id = self
            .parent(id)
            .ok_or_else(|| NbtError::InvalidOperation("Node has no parent".into()))?;
        if !self.is_list_container(parent_id) {
            return Err(NbtError::InvalidOperation(
                "Only items inside a TAG_List can be reordered".into(),
            ));
        }

        let pnode = self.nodes.get_mut(&parent_id).unwrap();
        let cur = pnode
            .children
            .iter()
            .position(|&c| c == id)
            .ok_or(NbtError::NodeNotFound(id.0))?;
        let new_idx = cur as isize + delta;
        if new_idx < 0 || new_idx >= pnode.children.len() as isize {
            return Err(NbtError::InvalidOperation("Already at boundary".into()));
        }
        let item = pnode.children.remove(cur);
        pnode.children.insert(new_idx as usize, item);
        pnode.data_modified = true;
        self.recompute_dirty_ancestors(parent_id);
        Ok(())
    }

    /// Saves all modified files, chunks, and Bedrock DB entries across all open roots.
    pub fn save_all(&mut self) -> Result<usize> {
        let mut saved_count = 0usize;
        let roots = self.roots.clone();
        for root in roots {
            if self.nodes.get(&root).map(|n| n.is_modified()).unwrap_or(false) {
                saved_count += self.save_subtree(root)?;
            }
        }
        Ok(saved_count)
    }

    /// Saves a specific `NbtFile` node (or the owning `NbtFile` ancestor of `node_id`) to a new path.
    pub fn save_as(
        &mut self,
        node_id: NodeId,
        new_path: &Path,
        compression: Compression,
    ) -> Result<NodeId> {
        let file_id = self
            .find_owning_nbt_file(node_id)
            .ok_or_else(|| NbtError::InvalidOperation("No NBT file selected for Save As".into()))?;

        if !self.is_loaded(file_id) {
            self.expand_node(file_id)?;
        }

        let (root_name, mut format) = match &self.nodes[&file_id].data {
            NodeData::NbtFile {
                root_name, format, ..
            } => (root_name.clone(), *format),
            _ => unreachable!(),
        };
        format.compression = compression;

        let root_map = self.collect_compound_map(file_id)?;
        let doc = NbtDocument {
            root_name,
            root: root_map,
            format,
        };
        write_nbt_file(new_path, &doc)?;

        if let Some(node) = self.nodes.get_mut(&file_id) {
            if let NodeData::NbtFile {
                path,
                format: fmt,
                entry_count_hint,
                ..
            } = &mut node.data
            {
                *path = new_path.to_path_buf();
                *fmt = format;
                *entry_count_hint = Some(node.children.len());
            }
        }
        self.clear_modified_subtree(file_id);
        self.recompute_dirty_ancestors(file_id);
        Ok(file_id)
    }

    fn save_subtree(&mut self, id: NodeId) -> Result<usize> {
        let mut saved = 0usize;
        let children = self.nodes[&id].children.clone();
        for cid in children {
            if self.nodes.get(&cid).map(|n| n.is_modified()).unwrap_or(false) {
                saved += self.save_subtree(cid)?;
            }
        }

        let data = self.nodes[&id].data.clone();
        match data {
            NodeData::NbtFile {
                path,
                root_name,
                format,
                loaded,
                ..
            } => {
                if loaded && self.nodes[&id].is_modified() {
                    let root_map = self.collect_compound_map(id)?;
                    let doc = NbtDocument {
                        root_name,
                        root: root_map,
                        format,
                    };
                    write_nbt_file(&path, &doc)?;
                    self.clear_modified_subtree(id);
                    saved += 1;
                }
            }
            NodeData::RegionChunk {
                region_path,
                region_kind,
                x,
                z,
                root_name,
                format,
                loaded,
                ..
            } => {
                if loaded && self.nodes[&id].is_modified() {
                    let root_map = self.collect_compound_map(id)?;
                    let doc = NbtDocument {
                        root_name,
                        root: root_map,
                        format,
                    };
                    let mut rf = RegionFile::open(&region_path, region_kind)?;
                    rf.write_chunk(x, z, &doc)?;
                    self.clear_modified_subtree(id);
                    saved += 1;
                }
            }
            NodeData::RegionFile {
                path,
                kind,
                deleted_chunks,
                ..
            } => {
                if !deleted_chunks.is_empty() {
                    let mut rf = RegionFile::open(&path, kind)?;
                    for (x, z) in deleted_chunks {
                        rf.delete_chunk(x, z)?;
                    }
                    if let Some(node) = self.nodes.get_mut(&id) {
                        if let NodeData::RegionFile { deleted_chunks, .. } = &mut node.data {
                            deleted_chunks.clear();
                        }
                    }
                    saved += 1;
                }
                self.clear_modified_subtree(id);
            }
            NodeData::BedrockDbEntry {
                db_path,
                raw_key,
                is_multi_compound,
                root_name,
                format,
                loaded,
                ..
            } => {
                if loaded && self.nodes[&id].is_modified() {
                    let root_map = self.collect_compound_map(id)?;
                    let doc = NbtDocument {
                        root_name,
                        root: root_map,
                        format,
                    };
                    write_bedrock_db_entry(&db_path, &raw_key, &doc, is_multi_compound)?;
                    self.clear_modified_subtree(id);
                    saved += 1;
                }
            }
            NodeData::BedrockDb {
                path,
                deleted_keys,
                ..
            } => {
                if !deleted_keys.is_empty() {
                    for key in deleted_keys {
                        delete_bedrock_db_entry(&path, &key)?;
                    }
                    if let Some(node) = self.nodes.get_mut(&id) {
                        if let NodeData::BedrockDb { deleted_keys, .. } = &mut node.data {
                            deleted_keys.clear();
                        }
                    }
                    saved += 1;
                }
                self.clear_modified_subtree(id);
            }
            _ => {}
        }

        self.recompute_dirty_ancestors(id);
        Ok(saved)
    }

    // ---- Internal helpers ----

    fn is_loaded(&self, id: NodeId) -> bool {
        match self.nodes.get(&id).map(|n| &n.data) {
            Some(NodeData::NbtFile { loaded, .. })
            | Some(NodeData::RegionFile { loaded, .. })
            | Some(NodeData::RegionChunk { loaded, .. })
            | Some(NodeData::BedrockDb { loaded, .. })
            | Some(NodeData::BedrockDbEntry { loaded, .. }) => *loaded,
            Some(NodeData::Directory { .. }) => self.nodes[&id].expanded,
            Some(NodeData::Tag { .. }) => true,
            None => false,
        }
    }

    fn is_named_compound_container(&self, id: NodeId) -> bool {
        matches!(
            self.nodes.get(&id).map(|n| &n.data),
            Some(
                NodeData::NbtFile { .. }
                    | NodeData::RegionChunk { .. }
                    | NodeData::BedrockDbEntry { .. }
                    | NodeData::Tag {
                        payload: TagPayload::Compound,
                        ..
                    }
            )
        )
    }

    fn is_list_container(&self, id: NodeId) -> bool {
        matches!(
            self.nodes.get(&id).map(|n| &n.data),
            Some(NodeData::Tag {
                payload: TagPayload::List { .. },
                ..
            })
        )
    }

    fn is_tag_container(&self, id: NodeId) -> bool {
        self.is_named_compound_container(id) || self.is_list_container(id)
    }

    fn container_accepts_tag(&self, container_id: NodeId, tag_type: TagType) -> bool {
        if tag_type == TagType::End {
            return false;
        }
        let Some(node) = self.nodes.get(&container_id) else {
            return false;
        };
        match &node.data {
            NodeData::NbtFile { .. }
            | NodeData::RegionChunk { .. }
            | NodeData::BedrockDbEntry { .. }
            | NodeData::Tag {
                payload: TagPayload::Compound,
                ..
            } => true,
            NodeData::Tag {
                payload: TagPayload::List { element_type },
                ..
            } => node.children.is_empty() || *element_type == tag_type,
            _ => false,
        }
    }

    fn find_owning_nbt_file(&self, mut cur: NodeId) -> Option<NodeId> {
        loop {
            let node = self.nodes.get(&cur)?;
            if matches!(node.data, NodeData::NbtFile { .. }) {
                return Some(cur);
            }
            cur = node.parent?;
        }
    }

    fn find_reloadable_ancestor(&self, mut cur: NodeId) -> Option<NodeId> {
        loop {
            let node = self.nodes.get(&cur)?;
            if !matches!(node.data, NodeData::Tag { .. }) {
                return Some(cur);
            }
            cur = node.parent?;
        }
    }

    /// Returns the raw tag name (for pre-filling Rename dialogs), or root name for `NbtFile`.
    pub fn node_tag_name(&self, id: NodeId) -> Option<String> {
        match &self.nodes.get(&id)?.data {
            NodeData::Tag { name, .. } => name.clone(),
            NodeData::NbtFile { root_name, .. } => Some(root_name.clone()),
            _ => None,
        }
    }

    /// Returns a human-readable format summary for the status bar (e.g., `"Java Big-Endian • GZip"`).
    pub fn node_format_summary(&self, id: NodeId) -> Option<String> {
        let mut cur = id;
        loop {
            let node = self.nodes.get(&cur)?;
            match &node.data {
                NodeData::NbtFile { format, loaded, .. } => {
                    if !*loaded {
                        return Some("NBT File (unexpanded)".to_string());
                    }
                    let edition = match (format.endian, format.bedrock_header) {
                        (Endian::Little, Some(hdr)) => {
                            format!("Bedrock Little-Endian (Header v{})", hdr.storage_version)
                        }
                        (Endian::Little, None) => "Bedrock Little-Endian".to_string(),
                        (Endian::Big, _) if format.nameless_root => {
                            "Java Big-Endian (Nameless Root)".to_string()
                        }
                        (Endian::Big, _) => "Java Big-Endian".to_string(),
                    };
                    return Some(format!("{edition} • {:?}", format.compression));
                }
                NodeData::RegionChunk { format, loaded, .. } => {
                    if *loaded {
                        return Some(format!("Anvil Chunk • {:?}", format.compression));
                    }
                    return Some("Anvil Chunk".to_string());
                }
                NodeData::RegionFile { kind, .. } => {
                    return Some(match kind {
                        RegionKind::Standard => "Minecraft Region (.mca/.mcr)".to_string(),
                        RegionKind::Cubic => "Cubic Chunks Region".to_string(),
                    });
                }
                NodeData::BedrockDb { .. } | NodeData::BedrockDbEntry { .. } => {
                    return Some("Bedrock Edition LevelDB (Little-Endian)".to_string());
                }
                NodeData::Directory { .. } => return Some("Directory".to_string()),
                NodeData::Tag { .. } => {
                    cur = node.parent?;
                }
            }
        }
    }

    /// Shared tag-name validator for Create/Rename dialogs across all native UIs.
    pub fn validate_tag_name(
        &self,
        container_id: NodeId,
        current_name: Option<&str>,
        candidate: &str,
    ) -> Result<String> {
        let trimmed = candidate.trim();
        if trimmed.is_empty() {
            return Err(NbtError::InvalidOperation(
                "Tag name cannot be empty.".into(),
            ));
        }
        if current_name != Some(trimmed)
            && self.child_names(container_id).iter().any(|n| n == trimmed)
        {
            return Err(NbtError::DuplicateTagName(trimmed.to_string()));
        }
        Ok(trimmed.to_string())
    }

    /// Shared helper for Create Tag dialogs: builds and inserts a new tag from UI form inputs.
    pub fn create_tag_from_inputs(
        &mut self,
        target_container: NodeId,
        tag_type: TagType,
        name: Option<&str>,
        initial_scalar_text: &str,
        list_element_type: TagType,
    ) -> Result<NodeId> {
        let value = match tag_type {
            TagType::List => TagValue::List {
                element_type: if list_element_type == TagType::End {
                    TagType::Compound
                } else {
                    list_element_type
                },
                elements: Vec::new(),
            },
            t if t.is_scalar() => {
                let mut v = TagValue::default_for(t);
                v.set_scalar_from_str(initial_scalar_text)?;
                v
            }
            t => TagValue::default_for(t),
        };
        self.create_tag(target_container, name.map(|s| s.to_string()), value)
    }

    fn make_unique_name(&self, container_id: NodeId, base: &str) -> String {
        let existing: HashSet<String> = self.child_names(container_id).into_iter().collect();
        if !existing.contains(base) {
            return base.to_string();
        }
        let mut idx = 1usize;
        loop {
            let candidate = format!("{base} (Copy {idx})");
            if !existing.contains(&candidate) {
                return candidate;
            }
            idx += 1;
        }
    }

    fn populate_compound_children(&mut self, parent_id: NodeId, map: IndexMap<String, TagValue>) {
        let mut child_ids = Vec::with_capacity(map.len());
        for (idx, (k, v)) in map.into_iter().enumerate() {
            let cid = self.insert_tag_subtree(parent_id, Some(k), v, idx);
            child_ids.push(cid);
        }
        if let Some(p) = self.nodes.get_mut(&parent_id) {
            p.next_insert_index = child_ids.len();
            p.children = child_ids;
        }
        self.sort_container_children(parent_id);
    }

    fn insert_tag_subtree(
        &mut self,
        parent: NodeId,
        name: Option<String>,
        value: TagValue,
        insert_index: usize,
    ) -> NodeId {
        match value {
            TagValue::Compound(map) => {
                let id = self.alloc_node(
                    Some(parent),
                    NodeData::Tag {
                        name,
                        payload: TagPayload::Compound,
                        insert_index,
                    },
                );
                self.populate_compound_children(id, map);
                id
            }
            TagValue::List {
                element_type,
                elements,
            } => {
                let id = self.alloc_node(
                    Some(parent),
                    NodeData::Tag {
                        name,
                        payload: TagPayload::List { element_type },
                        insert_index,
                    },
                );
                let mut child_ids = Vec::with_capacity(elements.len());
                for (i, el) in elements.into_iter().enumerate() {
                    let cid = self.insert_tag_subtree(id, None, el, i);
                    child_ids.push(cid);
                }
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.next_insert_index = child_ids.len();
                    node.children = child_ids;
                }
                id
            }
            leaf => {
                let payload = tag_value_to_leaf_payload(leaf).unwrap();
                self.alloc_node(
                    Some(parent),
                    NodeData::Tag {
                        name,
                        payload,
                        insert_index,
                    },
                )
            }
        }
    }

    fn sort_container_children(&mut self, container_id: NodeId) {
        let mode = self.sort_mode;
        let Some(children) = self.nodes.get(&container_id).map(|n| n.children.clone()) else {
            return;
        };

        let mut keyed: Vec<(NodeId, String, TagType, usize)> = children
            .into_iter()
            .filter_map(|cid| match &self.nodes.get(&cid)?.data {
                NodeData::Tag {
                    name,
                    payload,
                    insert_index,
                } => Some((
                    cid,
                    name.clone().unwrap_or_default(),
                    payload.tag_type(),
                    *insert_index,
                )),
                _ => None,
            })
            .collect();

        keyed.sort_by(|a, b| compare_tags(mode, &a.1, a.2, a.3, &b.1, b.2, b.3));

        if let Some(node) = self.nodes.get_mut(&container_id) {
            node.children = keyed.into_iter().map(|(id, _, _, _)| id).collect();
        }
    }

    pub(crate) fn extract_tag_value(&self, id: NodeId) -> Result<TagValue> {
        let node = self.nodes.get(&id).ok_or(NbtError::NodeNotFound(id.0))?;
        match &node.data {
            NodeData::Tag { payload, .. } => match payload {
                TagPayload::Byte(v) => Ok(TagValue::Byte(*v)),
                TagPayload::Short(v) => Ok(TagValue::Short(*v)),
                TagPayload::Int(v) => Ok(TagValue::Int(*v)),
                TagPayload::Long(v) => Ok(TagValue::Long(*v)),
                TagPayload::Float(v) => Ok(TagValue::Float(*v)),
                TagPayload::Double(v) => Ok(TagValue::Double(*v)),
                TagPayload::ByteArray(a) => Ok(TagValue::ByteArray(a.clone())),
                TagPayload::String(s) => Ok(TagValue::String(s.clone())),
                TagPayload::IntArray(a) => Ok(TagValue::IntArray(a.clone())),
                TagPayload::LongArray(a) => Ok(TagValue::LongArray(a.clone())),
                TagPayload::ShortArray(a) => Ok(TagValue::ShortArray(a.clone())),
                TagPayload::Compound => Ok(TagValue::Compound(self.collect_compound_map(id)?)),
                TagPayload::List { element_type } => {
                    let mut elements = Vec::with_capacity(node.children.len());
                    for &cid in &node.children {
                        elements.push(self.extract_tag_value(cid)?);
                    }
                    Ok(TagValue::List {
                        element_type: *element_type,
                        elements,
                    })
                }
            },
            _ => Err(NbtError::InvalidOperation("Node is not an NBT tag".into())),
        }
    }

    fn collect_compound_map(&self, container_id: NodeId) -> Result<IndexMap<String, TagValue>> {
        let node = self
            .nodes
            .get(&container_id)
            .ok_or(NbtError::NodeNotFound(container_id.0))?;
        // Preserve original file insertion order when serializing back to disk!
        let mut entries: Vec<(usize, String, NodeId)> = Vec::with_capacity(node.children.len());
        for &cid in &node.children {
            if let Some(cnode) = self.nodes.get(&cid) {
                if let NodeData::Tag {
                    name, insert_index, ..
                } = &cnode.data
                {
                    entries.push((*insert_index, name.clone().unwrap_or_default(), cid));
                }
            }
        }
        entries.sort_by_key(|(idx, _, _)| *idx);

        let mut map = IndexMap::with_capacity(entries.len());
        for (_, key, cid) in entries {
            map.insert(key, self.extract_tag_value(cid)?);
        }
        Ok(map)
    }

    fn recompute_dirty_ancestors(&mut self, start_id: NodeId) {
        let mut cur = self.parent(start_id);
        while let Some(pid) = cur {
            let any_child_mod = self
                .nodes
                .get(&pid)
                .map(|p| {
                    p.children
                        .iter()
                        .filter_map(|c| self.nodes.get(c))
                        .any(|cn| cn.is_modified())
                })
                .unwrap_or(false);
            if let Some(pnode) = self.nodes.get_mut(&pid) {
                pnode.child_modified = any_child_mod;
                cur = pnode.parent;
            } else {
                break;
            }
        }
    }

    fn clear_modified_subtree(&mut self, id: NodeId) {
        let mut stack = vec![id];
        while let Some(cur) = stack.pop() {
            if let Some(node) = self.nodes.get_mut(&cur) {
                node.data_modified = false;
                node.child_modified = false;
                stack.extend(node.children.iter().copied());
            }
        }
    }

    fn remove_subtree(&mut self, id: NodeId) {
        let mut stack = vec![id];
        while let Some(cur) = stack.pop() {
            if let Some(node) = self.nodes.remove(&cur) {
                stack.extend(node.children);
            }
        }
    }
}

/// Normalizes a CLI argument or dropped file URI (strips quotes, decodes `file://` percent-encoding).
pub fn normalize_cli_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
    let stripped = if let Some(rest) = trimmed
        .strip_prefix("file://localhost")
        .or_else(|| trimmed.strip_prefix("file://"))
    {
        percent_decode(rest)
    } else {
        trimmed.to_string()
    };

    #[cfg(windows)]
    let stripped = {
        // On Windows, `file:///C:/foo` becomes `/C:/foo` -> strip leading `/`
        if stripped.len() >= 3
            && stripped.starts_with('/')
            && stripped.as_bytes()[2] == b':'
        {
            stripped[1..].to_string()
        } else {
            stripped
        }
    };

    PathBuf::from(stripped)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Returns the default OS-specific Minecraft Java Edition `saves/` directory if present.
pub fn default_minecraft_saves_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join(".minecraft").join("saves"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|p| {
            PathBuf::from(p)
                .join("Library")
                .join("Application Support")
                .join("minecraft")
                .join("saves")
        })
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".minecraft").join("saves"))
    }
}

fn tag_value_to_leaf_payload(val: TagValue) -> Result<TagPayload> {
    match val {
        TagValue::Byte(v) => Ok(TagPayload::Byte(v)),
        TagValue::Short(v) => Ok(TagPayload::Short(v)),
        TagValue::Int(v) => Ok(TagPayload::Int(v)),
        TagValue::Long(v) => Ok(TagPayload::Long(v)),
        TagValue::Float(v) => Ok(TagPayload::Float(v)),
        TagValue::Double(v) => Ok(TagPayload::Double(v)),
        TagValue::ByteArray(a) => Ok(TagPayload::ByteArray(a)),
        TagValue::String(s) => Ok(TagPayload::String(s)),
        TagValue::IntArray(a) => Ok(TagPayload::IntArray(a)),
        TagValue::LongArray(a) => Ok(TagPayload::LongArray(a)),
        TagValue::ShortArray(a) => Ok(TagPayload::ShortArray(a)),
        other => Err(NbtError::InvalidOperation(format!(
            "Expected leaf tag, got {}",
            other.tag_type()
        ))),
    }
}
