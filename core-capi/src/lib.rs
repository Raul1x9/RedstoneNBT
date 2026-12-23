use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;
use std::ptr;

use redstone_nbt_core::clipboard::ClipboardEntry;
use redstone_nbt_core::search::SearchHit;
use redstone_nbt_core::sort::TagSortMode;
use redstone_nbt_core::tag::{Compression, TagType, TagValue};
use redstone_nbt_core::tree::{
    default_minecraft_saves_dir, normalize_cli_path, NodeId, Workspace,
};

pub struct RnWorkspace {
    ws: Workspace,
    last_search_hits: Vec<SearchHit>,
    last_error: Option<CString>,
}

impl RnWorkspace {
    fn clear_err(&mut self) {
        self.last_error = None;
    }

    fn set_err(&mut self, msg: impl Into<String>) {
        let s = msg.into().replace('\0', " ");
        self.last_error = CString::new(s).ok();
    }
}

#[repr(C)]
pub struct RnNodeView {
    pub id: u64,
    pub parent_id: u64,
    pub kind: u8,
    pub tag_prefix: *mut c_char,
    pub value_display: *mut c_char,
    pub full_display: *mut c_char,
    pub value_color: u8,
    pub is_scalar: bool,
    pub is_array: bool,
    pub is_container: bool,
    pub has_children_or_expandable: bool,
    pub is_expanded: bool,
    pub is_modified: bool,
}

#[repr(C)]
pub struct RnCapabilities {
    pub can_edit_value: bool,
    pub can_rename: bool,
    pub can_delete: bool,
    pub can_cut: bool,
    pub can_copy: bool,
    pub can_paste: bool,
    pub can_move_up: bool,
    pub can_move_down: bool,
    pub can_refresh: bool,
    pub can_add_mask: u16,
}

#[repr(C)]
pub struct RnU64Array {
    pub ptr: *mut u64,
    pub len: usize,
}

#[repr(C)]
pub struct RnBytes {
    pub ptr: *mut u8,
    pub len: usize,
}

#[repr(C)]
pub struct RnSearchHit {
    pub index: usize,
    pub display_path: *mut c_char,
    pub match_text: *mut c_char,
}

#[repr(C)]
pub struct RnSearchHitArray {
    pub ptr: *mut RnSearchHit,
    pub len: usize,
}

fn to_c_string(s: &str) -> *mut c_char {
    let clean = s.replace('\0', "");
    CString::new(clean)
        .map(CString::into_raw)
        .unwrap_or(ptr::null_mut())
}

unsafe fn from_c_str<'a>(s: *const c_char) -> &'a str {
    if s.is_null() {
        ""
    } else {
        unsafe { CStr::from_ptr(s) }.to_str().unwrap_or("")
    }
}

fn opt_id(id: u64) -> Option<NodeId> {
    if id == 0 { None } else { Some(NodeId(id)) }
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

fn vec_to_u64_array(mut v: Vec<u64>) -> RnU64Array {
    v.shrink_to_fit();
    let len = v.len();
    let ptr = v.as_mut_ptr();
    std::mem::forget(v);
    RnU64Array { ptr, len }
}

fn vec_to_bytes(mut v: Vec<u8>) -> RnBytes {
    v.shrink_to_fit();
    let len = v.len();
    let ptr = v.as_mut_ptr();
    std::mem::forget(v);
    RnBytes { ptr, len }
}

#[unsafe(no_mangle)]
pub extern "C" fn rn_workspace_new() -> *mut RnWorkspace {
    Box::into_raw(Box::new(RnWorkspace {
        ws: Workspace::new(),
        last_search_hits: Vec::new(),
        last_error: None,
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_workspace_free(ws: *mut RnWorkspace) {
    if !ws.is_null() {
        drop(unsafe { Box::from_raw(ws) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_last_error(ws: *const RnWorkspace) -> *const c_char {
    if ws.is_null() {
        return ptr::null();
    }
    match unsafe { &*ws }.last_error {
        Some(ref c) => c.as_ptr(),
        None => ptr::null(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_node_view_free(view: *mut RnNodeView) {
    if view.is_null() {
        return;
    }
    let v = unsafe { &mut *view };
    unsafe {
        rn_string_free(v.tag_prefix);
        rn_string_free(v.value_display);
        rn_string_free(v.full_display);
    }
    v.tag_prefix = ptr::null_mut();
    v.value_display = ptr::null_mut();
    v.full_display = ptr::null_mut();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_u64_array_free(arr: RnU64Array) {
    if !arr.ptr.is_null() && arr.len > 0 {
        drop(unsafe { Vec::from_raw_parts(arr.ptr, arr.len, arr.len) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_bytes_free(bytes: RnBytes) {
    if !bytes.ptr.is_null() && bytes.len > 0 {
        drop(unsafe { Vec::from_raw_parts(bytes.ptr, bytes.len, bytes.len) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_search_hits_free(arr: RnSearchHitArray) {
    if !arr.ptr.is_null() && arr.len > 0 {
        let hits = unsafe { Vec::from_raw_parts(arr.ptr, arr.len, arr.len) };
        for h in hits {
            unsafe {
                rn_string_free(h.display_path);
                rn_string_free(h.match_text);
            }
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_open_path(ws: *mut RnWorkspace, path: *const c_char) -> u64 {
    let w = unsafe { &mut *ws };
    w.clear_err();
    let p = unsafe { from_c_str(path) };
    match w.ws.open_path(Path::new(p)) {
        Ok(id) => id.0,
        Err(e) => {
            w.set_err(e.to_string());
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_create_new_nbt_file(
    ws: *mut RnWorkspace,
    path: *const c_char,
    compression_id: u8,
    root_name: *const c_char,
) -> u64 {
    let w = unsafe { &mut *ws };
    w.clear_err();
    let p = unsafe { from_c_str(path) };
    let r = unsafe { from_c_str(root_name) };
    match w.ws.create_new_nbt_file(Path::new(p), compression_from_id(compression_id), r) {
        Ok(id) => id.0,
        Err(e) => {
            w.set_err(e.to_string());
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_close_root(ws: *mut RnWorkspace, root_id: u64) -> bool {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.close_root(NodeId(root_id)) {
        Ok(()) => true,
        Err(e) => {
            w.set_err(e.to_string());
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_roots(ws: *const RnWorkspace) -> RnU64Array {
    let w = unsafe { &*ws };
    vec_to_u64_array(w.ws.roots().iter().map(|id| id.0).collect())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_children(ws: *const RnWorkspace, node_id: u64) -> RnU64Array {
    let w = unsafe { &*ws };
    vec_to_u64_array(w.ws.children(NodeId(node_id)).iter().map(|id| id.0).collect())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_parent(ws: *const RnWorkspace, node_id: u64) -> u64 {
    let w = unsafe { &*ws };
    w.ws.parent(NodeId(node_id)).map(|id| id.0).unwrap_or(0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_node_view(
    ws: *const RnWorkspace,
    node_id: u64,
    out_view: *mut RnNodeView,
) -> bool {
    if ws.is_null() || out_view.is_null() {
        return false;
    }
    let w = unsafe { &*ws };
    let Some(v) = w.ws.node_view(NodeId(node_id)) else {
        return false;
    };
    unsafe {
        *out_view = RnNodeView {
            id: v.id.0,
            parent_id: v.parent.map(|p| p.0).unwrap_or(0),
            kind: v.kind as u8,
            tag_prefix: to_c_string(&v.tag_prefix),
            value_display: to_c_string(&v.value_display),
            full_display: to_c_string(&v.full_display),
            value_color: v.value_color as u8,
            is_scalar: v.is_scalar,
            is_array: v.is_array,
            is_container: v.is_container,
            has_children_or_expandable: v.has_children_or_expandable,
            is_expanded: v.is_expanded,
            is_modified: v.is_modified,
        };
    }
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_capabilities(
    ws: *const RnWorkspace,
    selected_id: u64,
) -> RnCapabilities {
    let w = unsafe { &*ws };
    let c = w.ws.capabilities(opt_id(selected_id));
    RnCapabilities {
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

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_has_unsaved_changes(ws: *const RnWorkspace) -> bool {
    unsafe { &*ws }.ws.has_unsaved_changes()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_node_tag_name(ws: *const RnWorkspace, node_id: u64) -> *mut c_char {
    let s = unsafe { &*ws }
        .ws
        .node_tag_name(NodeId(node_id))
        .unwrap_or_default();
    to_c_string(&s)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_node_format_summary(
    ws: *const RnWorkspace,
    node_id: u64,
) -> *mut c_char {
    let s = unsafe { &*ws }
        .ws
        .node_format_summary(NodeId(node_id))
        .unwrap_or_default();
    to_c_string(&s)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_sort_mode(ws: *const RnWorkspace) -> u8 {
    unsafe { &*ws }.ws.sort_mode() as u8
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_set_sort_mode(ws: *mut RnWorkspace, mode: u8) {
    unsafe { &mut *ws }.ws.set_sort_mode(TagSortMode::from_u8(mode));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_expand_node(ws: *mut RnWorkspace, node_id: u64) -> bool {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.expand_node(NodeId(node_id)) {
        Ok(()) => true,
        Err(e) => {
            w.set_err(e.to_string());
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_collapse_node(ws: *mut RnWorkspace, node_id: u64) -> bool {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.collapse_node(NodeId(node_id)) {
        Ok(()) => true,
        Err(e) => {
            w.set_err(e.to_string());
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_expand_all(
    ws: *mut RnWorkspace,
    target_id: u64,
    max_depth: usize,
) -> bool {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.expand_all(opt_id(target_id), max_depth) {
        Ok(()) => true,
        Err(e) => {
            w.set_err(e.to_string());
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_collapse_all(ws: *mut RnWorkspace, target_id: u64) -> bool {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.collapse_all(opt_id(target_id)) {
        Ok(()) => true,
        Err(e) => {
            w.set_err(e.to_string());
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_refresh_node(ws: *mut RnWorkspace, node_id: u64) -> u64 {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.refresh_node(NodeId(node_id)) {
        Ok(id) => id.0,
        Err(e) => {
            w.set_err(e.to_string());
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_edit_scalar(
    ws: *mut RnWorkspace,
    node_id: u64,
    text: *const c_char,
) -> i32 {
    let w = unsafe { &mut *ws };
    w.clear_err();
    let t = unsafe { from_c_str(text) };
    match w.ws.edit_scalar(NodeId(node_id), t) {
        Ok(true) => 1,
        Ok(false) => 0,
        Err(e) => {
            w.set_err(e.to_string());
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_array_edit_string(ws: *mut RnWorkspace, node_id: u64) -> *mut c_char {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.array_edit_string(NodeId(node_id)) {
        Ok(s) => to_c_string(&s),
        Err(e) => {
            w.set_err(e.to_string());
            ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_edit_array(
    ws: *mut RnWorkspace,
    node_id: u64,
    text: *const c_char,
) -> i32 {
    let w = unsafe { &mut *ws };
    w.clear_err();
    let t = unsafe { from_c_str(text) };
    match w.ws.edit_array(NodeId(node_id), t) {
        Ok(true) => 1,
        Ok(false) => 0,
        Err(e) => {
            w.set_err(e.to_string());
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_target_container_for_new_tag(
    ws: *const RnWorkspace,
    selected_id: u64,
    tag_type: u8,
) -> u64 {
    let Ok(tt) = TagType::from_u8(tag_type) else {
        return 0;
    };
    unsafe { &*ws }
        .ws
        .target_container_for_new_tag(opt_id(selected_id), tt)
        .map(|id| id.0)
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_container_requires_name(
    ws: *const RnWorkspace,
    container_id: u64,
) -> bool {
    unsafe { &*ws }.ws.container_requires_name(NodeId(container_id))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_validate_tag_name(
    ws: *mut RnWorkspace,
    container_id: u64,
    current_name: *const c_char,
    candidate: *const c_char,
) -> bool {
    let w = unsafe { &mut *ws };
    w.clear_err();
    let cur = if current_name.is_null() {
        None
    } else {
        Some(unsafe { from_c_str(current_name) })
    };
    let cand = unsafe { from_c_str(candidate) };
    match w.ws.validate_tag_name(NodeId(container_id), cur, cand) {
        Ok(_) => true,
        Err(e) => {
            w.set_err(e.to_string());
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_validate_scalar_value(
    ws: *mut RnWorkspace,
    tag_type: u8,
    input: *const c_char,
) -> bool {
    let w = unsafe { &mut *ws };
    w.clear_err();
    let Ok(tt) = TagType::from_u8(tag_type) else {
        w.set_err("Invalid tag type");
        return false;
    };
    let mut val = TagValue::default_for(tt);
    let text = unsafe { from_c_str(input) };
    match val.set_scalar_from_str(text) {
        Ok(()) => true,
        Err(e) => {
            w.set_err(e.to_string());
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_create_tag_from_inputs(
    ws: *mut RnWorkspace,
    target_container: u64,
    tag_type: u8,
    name: *const c_char,
    has_name: bool,
    initial_value: *const c_char,
    list_elem_type: u8,
) -> u64 {
    let w = unsafe { &mut *ws };
    w.clear_err();
    let Ok(tt) = TagType::from_u8(tag_type) else {
        w.set_err("Invalid tag type");
        return 0;
    };
    let elem_tt = TagType::from_u8(list_elem_type).unwrap_or(TagType::Compound);
    let n = has_name.then(|| unsafe { from_c_str(name) });
    let val = unsafe { from_c_str(initial_value) };
    match w
        .ws
        .create_tag_from_inputs(NodeId(target_container), tt, n, val, elem_tt)
    {
        Ok(id) => id.0,
        Err(e) => {
            w.set_err(e.to_string());
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_rename_node(
    ws: *mut RnWorkspace,
    node_id: u64,
    new_name: *const c_char,
) -> bool {
    let w = unsafe { &mut *ws };
    w.clear_err();
    let n = unsafe { from_c_str(new_name) };
    match w.ws.rename_node(NodeId(node_id), n) {
        Ok(()) => true,
        Err(e) => {
            w.set_err(e.to_string());
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_delete_node(ws: *mut RnWorkspace, node_id: u64) -> bool {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.delete_node(NodeId(node_id)) {
        Ok(()) => true,
        Err(e) => {
            w.set_err(e.to_string());
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_copy_node(ws: *mut RnWorkspace, node_id: u64) -> RnBytes {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.copy_node(NodeId(node_id)).and_then(|e| e.to_bytes()) {
        Ok(bytes) => vec_to_bytes(bytes),
        Err(e) => {
            w.set_err(e.to_string());
            RnBytes {
                ptr: ptr::null_mut(),
                len: 0,
            }
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_cut_node(ws: *mut RnWorkspace, node_id: u64) -> RnBytes {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.cut_node(NodeId(node_id)).and_then(|e| e.to_bytes()) {
        Ok(bytes) => vec_to_bytes(bytes),
        Err(e) => {
            w.set_err(e.to_string());
            RnBytes {
                ptr: ptr::null_mut(),
                len: 0,
            }
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_set_clipboard_bytes(
    ws: *mut RnWorkspace,
    ptr_bytes: *const u8,
    len: usize,
) -> bool {
    let w = unsafe { &mut *ws };
    w.clear_err();
    if ptr_bytes.is_null() || len == 0 {
        return false;
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr_bytes, len) };
    match ClipboardEntry::from_bytes(slice) {
        Ok(entry) => {
            w.ws.set_clipboard(Some(entry));
            true
        }
        Err(e) => {
            w.set_err(e.to_string());
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_paste_into(ws: *mut RnWorkspace, selected_id: u64) -> u64 {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.paste_into(opt_id(selected_id)) {
        Ok(id) => id.0,
        Err(e) => {
            w.set_err(e.to_string());
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_move_list_item(
    ws: *mut RnWorkspace,
    node_id: u64,
    delta: i32,
) -> bool {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.move_list_item(NodeId(node_id), delta as isize) {
        Ok(()) => true,
        Err(e) => {
            w.set_err(e.to_string());
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_save_all(ws: *mut RnWorkspace) -> i64 {
    let w = unsafe { &mut *ws };
    w.clear_err();
    match w.ws.save_all() {
        Ok(count) => count as i64,
        Err(e) => {
            w.set_err(e.to_string());
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_save_as(
    ws: *mut RnWorkspace,
    node_id: u64,
    new_path: *const c_char,
    compression_id: u8,
) -> u64 {
    let w = unsafe { &mut *ws };
    w.clear_err();
    let p = unsafe { from_c_str(new_path) };
    match w
        .ws
        .save_as(NodeId(node_id), Path::new(p), compression_from_id(compression_id))
    {
        Ok(id) => id.0,
        Err(e) => {
            w.set_err(e.to_string());
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_search(
    ws: *mut RnWorkspace,
    query: *const c_char,
    max_results: usize,
) -> RnSearchHitArray {
    let w = unsafe { &mut *ws };
    w.clear_err();
    let q = unsafe { from_c_str(query) };
    let hits = w.ws.search(q, max_results);
    let mut out: Vec<RnSearchHit> = hits
        .iter()
        .enumerate()
        .map(|(index, h)| RnSearchHit {
            index,
            display_path: to_c_string(&h.display_path),
            match_text: to_c_string(&h.match_text),
        })
        .collect();
    w.last_search_hits = hits;

    out.shrink_to_fit();
    let len = out.len();
    let ptr = out.as_mut_ptr();
    std::mem::forget(out);
    RnSearchHitArray { ptr, len }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_navigate_search_hit(ws: *mut RnWorkspace, hit_index: usize) -> u64 {
    let w = unsafe { &mut *ws };
    w.clear_err();
    let Some(hit) = w.last_search_hits.get(hit_index).cloned() else {
        w.set_err(format!("Invalid search hit index: {hit_index}"));
        return 0;
    };
    match w.ws.navigate_to_hit(&hit) {
        Ok(id) => id.0,
        Err(e) => {
            w.set_err(e.to_string());
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rn_normalize_cli_path(raw: *const c_char) -> *mut c_char {
    let s = unsafe { from_c_str(raw) };
    to_c_string(&normalize_cli_path(s).to_string_lossy())
}

#[unsafe(no_mangle)]
pub extern "C" fn rn_default_minecraft_saves_dir() -> *mut c_char {
    let s = default_minecraft_saves_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    to_c_string(&s)
}
