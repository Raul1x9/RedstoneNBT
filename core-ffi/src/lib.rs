use std::path::Path;

use redstone_nbt_core::clipboard::ClipboardEntry;
use redstone_nbt_core::search::SearchHit;
use redstone_nbt_core::sort::TagSortMode;
use redstone_nbt_core::tag::{Compression, TagType, TagValue};
use redstone_nbt_core::tree::{
    default_minecraft_saves_dir as core_default_saves_dir,
    normalize_cli_path as core_normalize_cli_path, NodeId, Workspace,
};

#[cxx::bridge(namespace = "redstone::ffi")]
mod ffi {
    #[derive(Debug, Clone)]
    struct FfiNodeView {
        id: u64,
        parent_id: u64,
        kind: u8,
        tag_prefix: String,
        value_display: String,
        full_display: String,
        value_color: u8,
        is_scalar: bool,
        is_array: bool,
        is_container: bool,
        has_children_or_expandable: bool,
        is_expanded: bool,
        is_modified: bool,
    }

    #[derive(Debug, Clone)]
    struct FfiCapabilities {
        can_edit_value: bool,
        can_rename: bool,
        can_delete: bool,
        can_cut: bool,
        can_copy: bool,
        can_paste: bool,
        can_move_up: bool,
        can_move_down: bool,
        can_refresh: bool,
        can_add_mask: u16,
    }

    #[derive(Debug, Clone)]
    struct FfiSearchHit {
        index: usize,
        display_path: String,
        match_text: String,
    }

    extern "Rust" {
        type WorkspaceHandle;

        fn new_workspace() -> Box<WorkspaceHandle>;

        fn open_path(self: &mut WorkspaceHandle, path: &str) -> Result<u64>;
        fn create_new_nbt_file(
            self: &mut WorkspaceHandle,
            path: &str,
            compression_id: u8,
            root_name: &str,
        ) -> Result<u64>;
        fn close_root(self: &mut WorkspaceHandle, root_id: u64) -> Result<()>;

        fn roots(self: &WorkspaceHandle) -> Vec<u64>;
        fn children(self: &WorkspaceHandle, node_id: u64) -> Vec<u64>;
        fn parent(self: &WorkspaceHandle, node_id: u64) -> u64;
        fn node_view(self: &WorkspaceHandle, node_id: u64) -> Result<FfiNodeView>;
        fn capabilities(self: &WorkspaceHandle, selected_id: u64) -> FfiCapabilities;
        fn has_unsaved_changes(self: &WorkspaceHandle) -> bool;

        fn sort_mode(self: &WorkspaceHandle) -> u8;
        fn set_sort_mode(self: &mut WorkspaceHandle, mode: u8);

        fn expand_node(self: &mut WorkspaceHandle, node_id: u64) -> Result<()>;
        fn collapse_node(self: &mut WorkspaceHandle, node_id: u64) -> Result<()>;
        fn expand_all(self: &mut WorkspaceHandle, target_id: u64, max_depth: usize) -> Result<()>;
        fn collapse_all(self: &mut WorkspaceHandle, target_id: u64) -> Result<()>;
        fn refresh_node(self: &mut WorkspaceHandle, node_id: u64) -> Result<u64>;

        fn edit_scalar(self: &mut WorkspaceHandle, node_id: u64, text: &str) -> Result<bool>;
        fn array_edit_string(self: &WorkspaceHandle, node_id: u64) -> Result<String>;
        fn edit_array(self: &mut WorkspaceHandle, node_id: u64, text: &str) -> Result<bool>;

        fn target_container_for_new_tag(
            self: &WorkspaceHandle,
            selected_id: u64,
            tag_type: u8,
        ) -> u64;
        fn container_requires_name(self: &WorkspaceHandle, container_id: u64) -> bool;
        fn child_names(self: &WorkspaceHandle, container_id: u64) -> Vec<String>;
        fn validate_tag_name(
            self: &WorkspaceHandle,
            container_id: u64,
            current_name: &str,
            has_current: bool,
            candidate: &str,
        ) -> Result<String>;
        fn create_tag_from_inputs(
            self: &mut WorkspaceHandle,
            target_container: u64,
            tag_type: u8,
            name: &str,
            has_name: bool,
            initial_value: &str,
            list_elem_type: u8,
        ) -> Result<u64>;

        fn node_tag_name(self: &WorkspaceHandle, node_id: u64) -> String;
        fn rename_node(self: &mut WorkspaceHandle, node_id: u64, new_name: &str) -> Result<()>;
        fn delete_node(self: &mut WorkspaceHandle, node_id: u64) -> Result<()>;

        fn copy_node(self: &mut WorkspaceHandle, node_id: u64) -> Result<Vec<u8>>;
        fn cut_node(self: &mut WorkspaceHandle, node_id: u64) -> Result<Vec<u8>>;
        fn set_clipboard_bytes(self: &mut WorkspaceHandle, bytes: &[u8]) -> Result<()>;
        fn paste_into(self: &mut WorkspaceHandle, selected_id: u64) -> Result<u64>;

        fn move_list_item(self: &mut WorkspaceHandle, node_id: u64, delta: isize) -> Result<()>;

        fn save_all(self: &mut WorkspaceHandle) -> Result<usize>;
        fn save_as(
            self: &mut WorkspaceHandle,
            node_id: u64,
            new_path: &str,
            compression_id: u8,
        ) -> Result<u64>;

        fn search(
            self: &mut WorkspaceHandle,
            query: &str,
            max_results: usize,
        ) -> Vec<FfiSearchHit>;
        fn navigate_search_hit(self: &mut WorkspaceHandle, hit_index: usize) -> Result<u64>;

        fn node_format_summary(self: &WorkspaceHandle, node_id: u64) -> String;

        fn normalize_cli_path(raw: &str) -> String;
        fn default_minecraft_saves_dir() -> String;
        fn validate_scalar_value(tag_type: u8, input: &str) -> Result<()>;
    }
}

pub struct WorkspaceHandle {
    ws: Workspace,
    last_search_hits: Vec<SearchHit>,
}

fn new_workspace() -> Box<WorkspaceHandle> {
    Box::new(WorkspaceHandle {
        ws: Workspace::new(),
        last_search_hits: Vec::new(),
    })
}

fn opt_id(id: u64) -> Option<NodeId> {
    if id == 0 {
        None
    } else {
        Some(NodeId(id))
    }
}

fn compression_from_id(id: u8) -> Compression {
    match id {
        0 => Compression::None,
        1 => Compression::GZip,
        2 => Compression::Zlib,
        3 => Compression::Deflate,
        4 => Compression::Lz4Block,
        _ => Compression::GZip,
    }
}

impl WorkspaceHandle {
    fn open_path(&mut self, path: &str) -> Result<u64, String> {
        self.ws
            .open_path(Path::new(path))
            .map(|id| id.0)
            .map_err(|e| e.to_string())
    }

    fn create_new_nbt_file(
        &mut self,
        path: &str,
        compression_id: u8,
        root_name: &str,
    ) -> Result<u64, String> {
        self.ws
            .create_new_nbt_file(Path::new(path), compression_from_id(compression_id), root_name)
            .map(|id| id.0)
            .map_err(|e| e.to_string())
    }

    fn close_root(&mut self, root_id: u64) -> Result<(), String> {
        self.ws
            .close_root(NodeId(root_id))
            .map_err(|e| e.to_string())
    }

    fn roots(&self) -> Vec<u64> {
        self.ws.roots().iter().map(|id| id.0).collect()
    }

    fn children(&self, node_id: u64) -> Vec<u64> {
        self.ws
            .children(NodeId(node_id))
            .iter()
            .map(|id| id.0)
            .collect()
    }

    fn parent(&self, node_id: u64) -> u64 {
        self.ws.parent(NodeId(node_id)).map(|id| id.0).unwrap_or(0)
    }

    fn node_view(&self, node_id: u64) -> Result<ffi::FfiNodeView, String> {
        let v = self
            .ws
            .node_view(NodeId(node_id))
            .ok_or_else(|| format!("Node not found: {node_id}"))?;
        Ok(ffi::FfiNodeView {
            id: v.id.0,
            parent_id: v.parent.map(|p| p.0).unwrap_or(0),
            kind: v.kind as u8,
            tag_prefix: v.tag_prefix,
            value_display: v.value_display,
            full_display: v.full_display,
            value_color: v.value_color as u8,
            is_scalar: v.is_scalar,
            is_array: v.is_array,
            is_container: v.is_container,
            has_children_or_expandable: v.has_children_or_expandable,
            is_expanded: v.is_expanded,
            is_modified: v.is_modified,
        })
    }

    fn capabilities(&self, selected_id: u64) -> ffi::FfiCapabilities {
        let c = self.ws.capabilities(opt_id(selected_id));
        ffi::FfiCapabilities {
            can_edit_value: c.can_edit_value,
            can_rename: c.can_rename,
            can_delete: c.can_delete,
            can_cut: c.can_cut,
            can_copy: c.can_copy,
            can_paste: c.can_paste,
            can_move_up: c.can_move_up,
            can_move_down: c.can_move_down,
            can_refresh: c.can_refresh,
            can_add_mask: c.can_add_mask,
        }
    }

    fn has_unsaved_changes(&self) -> bool {
        self.ws.has_unsaved_changes()
    }

    fn sort_mode(&self) -> u8 {
        self.ws.sort_mode() as u8
    }

    fn set_sort_mode(&mut self, mode: u8) {
        self.ws.set_sort_mode(TagSortMode::from_u8(mode));
    }

    fn expand_node(&mut self, node_id: u64) -> Result<(), String> {
        self.ws
            .expand_node(NodeId(node_id))
            .map_err(|e| e.to_string())
    }

    fn collapse_node(&mut self, node_id: u64) -> Result<(), String> {
        self.ws
            .collapse_node(NodeId(node_id))
            .map_err(|e| e.to_string())
    }

    fn expand_all(&mut self, target_id: u64, max_depth: usize) -> Result<(), String> {
        self.ws
            .expand_all(opt_id(target_id), max_depth)
            .map_err(|e| e.to_string())
    }

    fn collapse_all(&mut self, target_id: u64) -> Result<(), String> {
        self.ws
            .collapse_all(opt_id(target_id))
            .map_err(|e| e.to_string())
    }

    fn refresh_node(&mut self, node_id: u64) -> Result<u64, String> {
        self.ws
            .refresh_node(NodeId(node_id))
            .map(|id| id.0)
            .map_err(|e| e.to_string())
    }

    fn edit_scalar(&mut self, node_id: u64, text: &str) -> Result<bool, String> {
        self.ws
            .edit_scalar(NodeId(node_id), text)
            .map_err(|e| e.to_string())
    }

    fn array_edit_string(&self, node_id: u64) -> Result<String, String> {
        self.ws
            .array_edit_string(NodeId(node_id))
            .map_err(|e| e.to_string())
    }

    fn edit_array(&mut self, node_id: u64, text: &str) -> Result<bool, String> {
        self.ws
            .edit_array(NodeId(node_id), text)
            .map_err(|e| e.to_string())
    }

    fn target_container_for_new_tag(&self, selected_id: u64, tag_type: u8) -> u64 {
        let Ok(tt) = TagType::from_u8(tag_type) else {
            return 0;
        };
        self.ws
            .target_container_for_new_tag(opt_id(selected_id), tt)
            .map(|id| id.0)
            .unwrap_or(0)
    }

    fn container_requires_name(&self, container_id: u64) -> bool {
        self.ws.container_requires_name(NodeId(container_id))
    }

    fn child_names(&self, container_id: u64) -> Vec<String> {
        self.ws.child_names(NodeId(container_id))
    }

    fn validate_tag_name(
        &self,
        container_id: u64,
        current_name: &str,
        has_current: bool,
        candidate: &str,
    ) -> Result<String, String> {
        let cur = has_current.then_some(current_name);
        self.ws
            .validate_tag_name(NodeId(container_id), cur, candidate)
            .map_err(|e| e.to_string())
    }

    fn create_tag_from_inputs(
        &mut self,
        target_container: u64,
        tag_type: u8,
        name: &str,
        has_name: bool,
        initial_value: &str,
        list_elem_type: u8,
    ) -> Result<u64, String> {
        let tt = TagType::from_u8(tag_type).map_err(|e| e.to_string())?;
        let elem_tt = TagType::from_u8(list_elem_type).unwrap_or(TagType::Compound);
        self.ws
            .create_tag_from_inputs(
                NodeId(target_container),
                tt,
                has_name.then_some(name),
                initial_value,
                elem_tt,
            )
            .map(|id| id.0)
            .map_err(|e| e.to_string())
    }

    fn node_tag_name(&self, node_id: u64) -> String {
        self.ws.node_tag_name(NodeId(node_id)).unwrap_or_default()
    }

    fn rename_node(&mut self, node_id: u64, new_name: &str) -> Result<(), String> {
        self.ws
            .rename_node(NodeId(node_id), new_name)
            .map_err(|e| e.to_string())
    }

    fn delete_node(&mut self, node_id: u64) -> Result<(), String> {
        self.ws
            .delete_node(NodeId(node_id))
            .map_err(|e| e.to_string())
    }

    fn copy_node(&mut self, node_id: u64) -> Result<Vec<u8>, String> {
        let entry = self
            .ws
            .copy_node(NodeId(node_id))
            .map_err(|e| e.to_string())?;
        entry.to_bytes().map_err(|e| e.to_string())
    }

    fn cut_node(&mut self, node_id: u64) -> Result<Vec<u8>, String> {
        let entry = self
            .ws
            .cut_node(NodeId(node_id))
            .map_err(|e| e.to_string())?;
        entry.to_bytes().map_err(|e| e.to_string())
    }

    fn set_clipboard_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        let entry = ClipboardEntry::from_bytes(bytes).map_err(|e| e.to_string())?;
        self.ws.set_clipboard(Some(entry));
        Ok(())
    }

    fn paste_into(&mut self, selected_id: u64) -> Result<u64, String> {
        self.ws
            .paste_into(opt_id(selected_id))
            .map(|id| id.0)
            .map_err(|e| e.to_string())
    }

    fn move_list_item(&mut self, node_id: u64, delta: isize) -> Result<(), String> {
        self.ws
            .move_list_item(NodeId(node_id), delta)
            .map_err(|e| e.to_string())
    }

    fn save_all(&mut self) -> Result<usize, String> {
        self.ws.save_all().map_err(|e| e.to_string())
    }

    fn save_as(
        &mut self,
        node_id: u64,
        new_path: &str,
        compression_id: u8,
    ) -> Result<u64, String> {
        self.ws
            .save_as(
                NodeId(node_id),
                Path::new(new_path),
                compression_from_id(compression_id),
            )
            .map(|id| id.0)
            .map_err(|e| e.to_string())
    }

    fn search(&mut self, query: &str, max_results: usize) -> Vec<ffi::FfiSearchHit> {
        let hits = self.ws.search(query, max_results);
        let out = hits
            .iter()
            .enumerate()
            .map(|(index, h)| ffi::FfiSearchHit {
                index,
                display_path: h.display_path.clone(),
                match_text: h.match_text.clone(),
            })
            .collect();
        self.last_search_hits = hits;
        out
    }

    fn navigate_search_hit(&mut self, hit_index: usize) -> Result<u64, String> {
        let hit = self
            .last_search_hits
            .get(hit_index)
            .cloned()
            .ok_or_else(|| format!("Invalid search hit index: {hit_index}"))?;
        self.ws
            .navigate_to_hit(&hit)
            .map(|id| id.0)
            .map_err(|e| e.to_string())
    }

    fn node_format_summary(&self, node_id: u64) -> String {
        self.ws
            .node_format_summary(NodeId(node_id))
            .unwrap_or_default()
    }
}

fn normalize_cli_path(raw: &str) -> String {
    core_normalize_cli_path(raw).to_string_lossy().into_owned()
}

fn default_minecraft_saves_dir() -> String {
    core_default_saves_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn validate_scalar_value(tag_type: u8, input: &str) -> Result<(), String> {
    let tt = TagType::from_u8(tag_type).map_err(|e| e.to_string())?;
    let mut val = TagValue::default_for(tt);
    val.set_scalar_from_str(input).map_err(|e| e.to_string())
}
