use std::fs;
use std::path::Path;

use crate::bedrock_db::{
    for_each_bedrock_nbt_entry, is_bedrock_db_dir, read_bedrock_db_entry,
};
use crate::codec::read_nbt_file;
use crate::error::{NbtError, Result};
use crate::region::{
    is_cubic_region_filename, is_standard_region_filename, RegionFile, RegionKind,
};
use crate::tag::TagValue;
use crate::tree::{is_supported_nbt_filename, NodeData, NodeId, Workspace};

/// One step in a path from a root `NodeId` to a matched descendant node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavStep {
    /// Child file or folder name inside a `Directory`.
    DirEntry(String),
    /// Chunk `(x, z)` inside a `RegionFile` / `CubicRegionFile`.
    RegionChunk(usize, usize),
    /// Raw LevelDB key inside a `BedrockDb`.
    BedrockKey(Vec<u8>),
    /// Named child inside a `Compound` / `NbtFile` / `RegionChunk` / `BedrockDbEntry`.
    CompoundKey(String),
    /// Index inside a `TAG_List`.
    ListIndex(usize),
}

/// A search match returned by `Workspace::search`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub root_id: NodeId,
    pub nav_path: Vec<NavStep>,
    pub display_path: String,
    pub match_text: String,
}

struct QueryMatcher {
    lower: String,
    is_ascii: bool,
}

impl QueryMatcher {
    fn new(query: &str) -> Self {
        let lower = query.trim().to_lowercase();
        let is_ascii = lower.is_ascii();
        Self { lower, is_ascii }
    }

    #[inline]
    fn matches(&self, haystack: &str) -> bool {
        if self.is_ascii {
            contains_ascii_ci(haystack.as_bytes(), self.lower.as_bytes())
        } else {
            haystack.to_lowercase().contains(&self.lower)
        }
    }
}

/// Zero-allocation case-insensitive ASCII substring search (`needle` must already be lowercase ASCII).
#[inline]
fn contains_ascii_ci(haystack: &[u8], needle_lower: &[u8]) -> bool {
    let nlen = needle_lower.len();
    if nlen == 0 {
        return true;
    }
    if haystack.len() < nlen {
        return false;
    }
    let first = needle_lower[0];
    let limit = haystack.len() - nlen;
    let mut i = 0;
    while i <= limit {
        if haystack[i].to_ascii_lowercase() == first {
            let mut ok = true;
            for j in 1..nlen {
                if haystack[i + j].to_ascii_lowercase() != needle_lower[j] {
                    ok = false;
                    break;
                }
            }
            if ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

struct SearchCtx<'a> {
    root_id: NodeId,
    matcher: &'a QueryMatcher,
    max_results: usize,
    nav: Vec<NavStep>,
    labels: Vec<String>,
    hits: Vec<SearchHit>,
}

impl<'a> SearchCtx<'a> {
    #[inline]
    fn is_full(&self) -> bool {
        self.hits.len() >= self.max_results
    }

    fn record_hit(&mut self, match_text: String) {
        let display_path = self.labels.join(" > ");
        self.hits.push(SearchHit {
            root_id: self.root_id,
            nav_path: self.nav.clone(),
            display_path,
            match_text,
        });
    }
}

impl Workspace {
    /// Performs a fast, low-memory case-insensitive substring search across all open roots.
    ///
    /// - Searches already-loaded nodes in memory (including unsaved edits).
    /// - Streams unloaded files, region chunks (reusing one OS file handle per `.mca`),
    ///   and Bedrock LevelDB entries one-by-one without retaining ASTs in RAM.
    /// - Lazily builds breadcrumb `display_path` strings only when a hit actually matches.
    pub fn search(&self, query: &str, max_results: usize) -> Vec<SearchHit> {
        let matcher = QueryMatcher::new(query);
        if matcher.lower.is_empty() || max_results == 0 {
            return Vec::new();
        }

        let mut all_hits = Vec::new();
        for &root_id in &self.roots {
            if all_hits.len() >= max_results {
                break;
            }
            if let Some(view) = self.node_view(root_id) {
                let remaining = max_results - all_hits.len();
                let mut ctx = SearchCtx {
                    root_id,
                    matcher: &matcher,
                    max_results: remaining,
                    nav: Vec::with_capacity(16),
                    labels: vec![view.full_display.clone()],
                    hits: Vec::new(),
                };
                self.search_arena_node(root_id, &view.full_display, &mut ctx);
                all_hits.extend(ctx.hits);
            }
        }
        all_hits
    }

    /// Lazily expands ONLY the ancestors needed to reach `hit` and returns its live `NodeId`.
    pub fn navigate_to_hit(&mut self, hit: &SearchHit) -> Result<NodeId> {
        let mut cur = hit.root_id;
        if !self.nodes.contains_key(&cur) {
            return Err(NbtError::NodeNotFound(cur.0));
        }

        for step in &hit.nav_path {
            self.expand_node(cur)?;
            let next = match step {
                NavStep::DirEntry(name) => self.find_child(cur, |n| match &n.data {
                    NodeData::Directory { path }
                    | NodeData::NbtFile { path, .. }
                    | NodeData::RegionFile { path, .. }
                    | NodeData::BedrockDb { path, .. } => {
                        path.file_name().and_then(|s| s.to_str()) == Some(name.as_str())
                    }
                    _ => false,
                }),
                NavStep::RegionChunk(tx, tz) => self.find_child(cur, |n| {
                    matches!(n.data, NodeData::RegionChunk { x, z, .. } if x == *tx && z == *tz)
                }),
                NavStep::BedrockKey(raw) => self.find_child(cur, |n| {
                    matches!(&n.data, NodeData::BedrockDbEntry { raw_key, .. } if raw_key == raw)
                }),
                NavStep::CompoundKey(k) => self.find_child(cur, |n| {
                    matches!(&n.data, NodeData::Tag { name: Some(n), .. } if n == k)
                }),
                NavStep::ListIndex(idx) => self.children(cur).get(*idx).copied(),
            };

            cur = next.ok_or_else(|| {
                NbtError::InvalidOperation(format!("Could not resolve search step {step:?}"))
            })?;
        }

        Ok(cur)
    }

    fn find_child<F>(&self, parent: NodeId, pred: F) -> Option<NodeId>
    where
        F: Fn(&crate::tree::TreeNode) -> bool,
    {
        for &cid in self.children(parent) {
            if let Some(node) = self.nodes.get(&cid) {
                if pred(node) {
                    return Some(cid);
                }
            }
        }
        None
    }

    fn search_arena_node(&self, node_id: NodeId, full_display: &str, ctx: &mut SearchCtx<'_>) {
        if ctx.is_full() {
            return;
        }
        let Some(node) = self.nodes.get(&node_id) else {
            return;
        };

        if ctx.matcher.matches(full_display) {
            ctx.record_hit(full_display.to_string());
            if ctx.is_full() {
                return;
            }
        }

        match &node.data {
            NodeData::Directory { path } if !node.expanded && node.children.is_empty() => {
                stream_search_dir(path, ctx);
            }
            NodeData::NbtFile {
                path,
                loaded: false,
                ..
            } => {
                stream_search_nbt_file(path, ctx);
            }
            NodeData::RegionFile {
                path,
                kind,
                loaded: false,
                ..
            } => {
                stream_search_region(path, *kind, ctx);
            }
            NodeData::RegionChunk {
                region_path,
                region_kind,
                x,
                z,
                loaded: false,
                ..
            } => {
                if let Ok(rf) = RegionFile::open(region_path, *region_kind) {
                    if let Ok(Some(doc)) = rf.read_chunk(*x, *z) {
                        stream_search_compound(&doc.root, ctx);
                    }
                }
            }
            NodeData::BedrockDb {
                path,
                loaded: false,
                ..
            } => {
                stream_search_bedrock_db(path, ctx);
            }
            NodeData::BedrockDbEntry {
                db_path,
                raw_key,
                loaded: false,
                ..
            } => {
                if let Ok((doc, _)) = read_bedrock_db_entry(db_path, raw_key) {
                    stream_search_compound(&doc.root, ctx);
                }
            }
            _ => {
                let parent_is_list = matches!(
                    node.data,
                    NodeData::Tag {
                        payload: crate::tree::TagPayload::List { .. },
                        ..
                    }
                );
                for (idx, &cid) in node.children.iter().enumerate() {
                    if ctx.is_full() {
                        break;
                    }
                    let Some(cnode) = self.nodes.get(&cid) else {
                        continue;
                    };
                    let Some(cview) = self.node_view(cid) else {
                        continue;
                    };
                    let step = if parent_is_list {
                        NavStep::ListIndex(idx)
                    } else {
                        match &cnode.data {
                            NodeData::Directory { path }
                            | NodeData::NbtFile { path, .. }
                            | NodeData::RegionFile { path, .. }
                            | NodeData::BedrockDb { path, .. } => NavStep::DirEntry(
                                path.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned(),
                            ),
                            NodeData::RegionChunk { x, z, .. } => NavStep::RegionChunk(*x, *z),
                            NodeData::BedrockDbEntry { raw_key, .. } => {
                                NavStep::BedrockKey(raw_key.clone())
                            }
                            NodeData::Tag { name, .. } => {
                                NavStep::CompoundKey(name.clone().unwrap_or_default())
                            }
                        }
                    };
                    ctx.nav.push(step);
                    ctx.labels.push(cview.full_display.clone());
                    self.search_arena_node(cid, &cview.full_display, ctx);
                    ctx.labels.pop();
                    ctx.nav.pop();
                }
            }
        }
    }
}

fn stream_search_dir(dir: &Path, ctx: &mut SearchCtx<'_>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if ctx.is_full() {
            break;
        }
        let p = entry.path();
        let name = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();

        if p.is_dir() {
            ctx.nav.push(NavStep::DirEntry(name.clone()));
            if is_bedrock_db_dir(&p) {
                let label = format!("{name} [Bedrock LevelDB]");
                ctx.labels.push(label.clone());
                if ctx.matcher.matches(&label) {
                    ctx.record_hit(label);
                }
                if !ctx.is_full() {
                    stream_search_bedrock_db(&p, ctx);
                }
                ctx.labels.pop();
            } else {
                ctx.labels.push(name.clone());
                if ctx.matcher.matches(&name) {
                    ctx.record_hit(name);
                }
                if !ctx.is_full() {
                    stream_search_dir(&p, ctx);
                }
                ctx.labels.pop();
            }
            ctx.nav.pop();
        } else if is_cubic_region_filename(&p) {
            ctx.nav.push(NavStep::DirEntry(name.clone()));
            ctx.labels.push(name.clone());
            if ctx.matcher.matches(&name) {
                ctx.record_hit(name);
            }
            if !ctx.is_full() {
                stream_search_region(&p, RegionKind::Cubic, ctx);
            }
            ctx.labels.pop();
            ctx.nav.pop();
        } else if is_standard_region_filename(&p) {
            ctx.nav.push(NavStep::DirEntry(name.clone()));
            ctx.labels.push(name.clone());
            if ctx.matcher.matches(&name) {
                ctx.record_hit(name);
            }
            if !ctx.is_full() {
                stream_search_region(&p, RegionKind::Standard, ctx);
            }
            ctx.labels.pop();
            ctx.nav.pop();
        } else if is_supported_nbt_filename(&p) {
            ctx.nav.push(NavStep::DirEntry(name.clone()));
            ctx.labels.push(name.clone());
            if ctx.matcher.matches(&name) {
                ctx.record_hit(name);
            }
            if !ctx.is_full() {
                stream_search_nbt_file(&p, ctx);
            }
            ctx.labels.pop();
            ctx.nav.pop();
        }
    }
}

fn stream_search_nbt_file(path: &Path, ctx: &mut SearchCtx<'_>) {
    if let Ok(doc) = read_nbt_file(path) {
        stream_search_compound(&doc.root, ctx);
    }
}

fn stream_search_region(path: &Path, kind: RegionKind, ctx: &mut SearchCtx<'_>) {
    let Ok(rf) = RegionFile::open(path, kind) else {
        return;
    };
    let Ok(mut handle) = rf.open_read_handle() else {
        return;
    };

    for (x, z) in rf.present_chunks() {
        if ctx.is_full() {
            break;
        }
        let chunk_label = rf.chunk_display_name(x, z);
        ctx.nav.push(NavStep::RegionChunk(x, z));
        ctx.labels.push(chunk_label.clone());

        if ctx.matcher.matches(&chunk_label) {
            ctx.record_hit(chunk_label);
        }

        if !ctx.is_full() {
            if let Ok(Some(doc)) = rf.read_chunk_with_file(&mut handle, x, z) {
                stream_search_compound(&doc.root, ctx);
            }
        }
        ctx.labels.pop();
        ctx.nav.pop();
    }
}

fn stream_search_bedrock_db(db_path: &Path, ctx: &mut SearchCtx<'_>) {
    let _ = for_each_bedrock_nbt_entry(db_path, |info, doc| {
        if ctx.is_full() {
            return false;
        }
        ctx.nav.push(NavStep::BedrockKey(info.raw_key.clone()));
        ctx.labels.push(info.display_name.clone());

        if ctx.matcher.matches(&info.display_name) {
            ctx.record_hit(info.display_name.clone());
        }

        if !ctx.is_full() {
            stream_search_compound(&doc.root, ctx);
        }
        ctx.labels.pop();
        ctx.nav.pop();
        !ctx.is_full()
    });
}

fn stream_search_compound(map: &indexmap::IndexMap<String, TagValue>, ctx: &mut SearchCtx<'_>) {
    for (k, v) in map {
        if ctx.is_full() {
            break;
        }
        // Fast pre-check: check key or string value directly without formatting if possible
        let is_hit = match v {
            TagValue::String(s) => ctx.matcher.matches(k) || ctx.matcher.matches(s),
            _ => {
                if ctx.matcher.matches(k) {
                    true
                } else {
                    let vd = v.value_display();
                    ctx.matcher.matches(&vd)
                }
            }
        };

        let needs_descend = matches!(v, TagValue::Compound(_) | TagValue::List { .. });
        if is_hit || needs_descend {
            let display = if k.is_empty() {
                v.value_display()
            } else {
                format!("{k}: {}", v.value_display())
            };
            ctx.nav.push(NavStep::CompoundKey(k.clone()));
            ctx.labels.push(display.clone());

            if is_hit {
                ctx.record_hit(display);
            }
            if !ctx.is_full() && needs_descend {
                stream_search_value(v, ctx);
            }

            ctx.labels.pop();
            ctx.nav.pop();
        }
    }
}

fn stream_search_value(val: &TagValue, ctx: &mut SearchCtx<'_>) {
    match val {
        TagValue::Compound(map) => {
            stream_search_compound(map, ctx);
        }
        TagValue::List { elements, .. } => {
            for (idx, el) in elements.iter().enumerate() {
                if ctx.is_full() {
                    break;
                }
                let is_hit = match el {
                    TagValue::String(s) => ctx.matcher.matches(s),
                    _ => ctx.matcher.matches(&el.value_display()),
                };
                let needs_descend = matches!(el, TagValue::Compound(_) | TagValue::List { .. });
                if is_hit || needs_descend {
                    let display = el.value_display();
                    ctx.nav.push(NavStep::ListIndex(idx));
                    ctx.labels.push(display.clone());
                    if is_hit {
                        ctx.record_hit(display);
                    }
                    if !ctx.is_full() && needs_descend {
                        stream_search_value(el, ctx);
                    }
                    ctx.labels.pop();
                    ctx.nav.pop();
                }
            }
        }
        _ => {}
    }
}
