import Foundation

final class NodeView {
    let id: UInt64
    let parentId: UInt64
    let kind: UInt8
    let tagPrefix: String
    let valueDisplay: String
    let fullDisplay: String
    let valueColor: UInt8
    let isScalar: Bool
    let isArray: Bool
    let isContainer: Bool
    let hasChildrenOrExpandable: Bool
    let isExpanded: Bool
    let isModified: Bool

    init(from raw: RnNodeView) {
        self.id = raw.id
        self.parentId = raw.parent_id
        self.kind = raw.kind
        self.tagPrefix = raw.tag_prefix.map { String(cString: $0) } ?? ""
        self.valueDisplay = raw.value_display.map { String(cString: $0) } ?? ""
        self.fullDisplay = raw.full_display.map { String(cString: $0) } ?? ""
        self.valueColor = raw.value_color
        self.isScalar = raw.is_scalar
        self.isArray = raw.is_array
        self.isContainer = raw.is_container
        self.hasChildrenOrExpandable = raw.has_children_or_expandable
        self.isExpanded = raw.is_expanded
        self.isModified = raw.is_modified
    }
}

struct SearchHitItem {
    let index: Int
    let displayPath: String
    let matchText: String
}

/// Reference-type item token for NSOutlineView identity (NSOutlineView requires object identity).
final class OutlineItem: NSObject {
    let nodeId: UInt64
    init(nodeId: UInt64) {
        self.nodeId = nodeId
    }
}

final class RustWorkspace {
    private let handle: OpaquePointer
    private var itemCache: [UInt64: OutlineItem] = [:]

    init() {
        self.handle = rn_workspace_new()!
    }

    deinit {
        rn_workspace_free(handle)
    }

    func item(for nodeId: UInt64) -> OutlineItem {
        if let existing = itemCache[nodeId] {
            return existing
        }
        let created = OutlineItem(nodeId: nodeId)
        itemCache[nodeId] = created
        return created
    }

    func clearItemCache() {
        itemCache.removeAll(keepingCapacity: true)
    }

    func lastError() -> String {
        guard let ptr = rn_last_error(handle) else { return "Unknown error" }
        return String(cString: ptr)
    }

    private func takeString(_ ptr: UnsafeMutablePointer<CChar>?) -> String {
        guard let p = ptr else { return "" }
        defer { rn_string_free(p) }
        return String(cString: p)
    }

    private func takeU64Array(_ arr: RnU64Array) -> [UInt64] {
        defer { rn_u64_array_free(arr) }
        guard let p = arr.ptr, arr.len > 0 else { return [] }
        return Array(UnsafeBufferPointer(start: p, count: arr.len))
    }

    private func takeBytes(_ bytes: RnBytes) -> Data? {
        defer { rn_bytes_free(bytes) }
        guard let p = bytes.ptr, bytes.len > 0 else { return nil }
        return Data(bytes: p, count: bytes.len)
    }

    func openPath(_ path: String) -> UInt64 {
        path.withCString { rn_open_path(handle, $0) }
    }

    func createNewNbtFile(path: String, compressionId: UInt8, rootName: String = "") -> UInt64 {
        path.withCString { p in
            rootName.withCString { r in
                rn_create_new_nbt_file(handle, p, compressionId, r)
            }
        }
    }

    func closeRoot(_ rootId: UInt64) -> Bool {
        rn_close_root(handle, rootId)
    }

    func roots() -> [UInt64] {
        takeU64Array(rn_roots(handle))
    }

    func children(of nodeId: UInt64) -> [UInt64] {
        takeU64Array(rn_children(handle, nodeId))
    }

    func parent(of nodeId: UInt64) -> UInt64 {
        rn_parent(handle, nodeId)
    }

    func nodeView(of nodeId: UInt64) -> NodeView? {
        var raw = RnNodeView()
        guard rn_node_view(handle, nodeId, &raw) else { return nil }
        defer { rn_node_view_free(&raw) }
        return NodeView(from: raw)
    }

    func capabilities(selectedId: UInt64) -> RnCapabilities {
        rn_capabilities(handle, selectedId)
    }

    func hasUnsavedChanges() -> Bool {
        rn_has_unsaved_changes(handle)
    }

    func sortMode() -> UInt8 {
        rn_sort_mode(handle)
    }

    func setSortMode(_ mode: UInt8) {
        rn_set_sort_mode(handle, mode)
    }

    func expandNode(_ nodeId: UInt64) -> Bool {
        rn_expand_node(handle, nodeId)
    }

    func collapseNode(_ nodeId: UInt64) -> Bool {
        rn_collapse_node(handle, nodeId)
    }

    func expandAll(targetId: UInt64, maxDepth: Int = 5) -> Bool {
        rn_expand_all(handle, targetId, maxDepth)
    }

    func collapseAll(targetId: UInt64) -> Bool {
        rn_collapse_all(handle, targetId)
    }

    func refreshNode(_ nodeId: UInt64) -> UInt64 {
        rn_refresh_node(handle, nodeId)
    }

    func editScalar(nodeId: UInt64, text: String) -> Int32 {
        text.withCString { rn_edit_scalar(handle, nodeId, $0) }
    }

    func arrayEditString(nodeId: UInt64) -> String? {
        guard let p = rn_array_edit_string(handle, nodeId) else { return nil }
        defer { rn_string_free(p) }
        return String(cString: p)
    }

    func editArray(nodeId: UInt64, text: String) -> Int32 {
        text.withCString { rn_edit_array(handle, nodeId, $0) }
    }

    func targetContainerForNewTag(selectedId: UInt64, tagType: UInt8) -> UInt64 {
        rn_target_container_for_new_tag(handle, selectedId, tagType)
    }

    func containerRequiresName(_ containerId: UInt64) -> Bool {
        rn_container_requires_name(handle, containerId)
    }

    func validateTagName(containerId: UInt64, currentName: String?, candidate: String) -> Bool {
        if let cur = currentName {
            return cur.withCString { c in
                candidate.withCString { cand in
                    rn_validate_tag_name(handle, containerId, c, cand)
                }
            }
        } else {
            return candidate.withCString { cand in
                rn_validate_tag_name(handle, containerId, nil, cand)
            }
        }
    }

    func validateScalarValue(tagType: UInt8, input: String) -> Bool {
        input.withCString { rn_validate_scalar_value(handle, tagType, $0) }
    }

    func createTagFromInputs(
        targetContainer: UInt64,
        tagType: UInt8,
        name: String?,
        initialValue: String,
        listElemType: UInt8
    ) -> UInt64 {
        let nameStr = name ?? ""
        return nameStr.withCString { n in
            initialValue.withCString { v in
                rn_create_tag_from_inputs(handle, targetContainer, tagType, n, name != nil, v, listElemType)
            }
        }
    }

    func nodeTagName(_ nodeId: UInt64) -> String {
        takeString(rn_node_tag_name(handle, nodeId))
    }

    func nodeFormatSummary(_ nodeId: UInt64) -> String {
        takeString(rn_node_format_summary(handle, nodeId))
    }

    func renameNode(_ nodeId: UInt64, newName: String) -> Bool {
        newName.withCString { rn_rename_node(handle, nodeId, $0) }
    }

    func deleteNode(_ nodeId: UInt64) -> Bool {
        rn_delete_node(handle, nodeId)
    }

    func copyNode(_ nodeId: UInt64) -> Data? {
        takeBytes(rn_copy_node(handle, nodeId))
    }

    func cutNode(_ nodeId: UInt64) -> Data? {
        takeBytes(rn_cut_node(handle, nodeId))
    }

    func setClipboardBytes(_ data: Data) -> Bool {
        data.withUnsafeBytes { rawBuf in
            guard let base = rawBuf.bindMemory(to: UInt8.self).baseAddress else { return false }
            return rn_set_clipboard_bytes(handle, base, data.count)
        }
    }

    func pasteInto(selectedId: UInt64) -> UInt64 {
        rn_paste_into(handle, selectedId)
    }

    func moveListItem(_ nodeId: UInt64, delta: Int32) -> Bool {
        rn_move_list_item(handle, nodeId, delta)
    }

    func saveAll() -> Int64 {
        rn_save_all(handle)
    }

    func saveAs(nodeId: UInt64, newPath: String, compressionId: UInt8) -> UInt64 {
        newPath.withCString { rn_save_as(handle, nodeId, $0, compressionId) }
    }

    func search(query: String, maxResults: Int = 2000) -> [SearchHitItem] {
        let arr = query.withCString { rn_search(handle, $0, maxResults) }
        defer { rn_search_hits_free(arr) }
        guard let ptr = arr.ptr, arr.len > 0 else { return [] }
        var out: [SearchHitItem] = []
        out.reserveCapacity(arr.len)
        for i in 0..<arr.len {
            let h = ptr[i]
            let dp = h.display_path.map { String(cString: $0) } ?? ""
            let mt = h.match_text.map { String(cString: $0) } ?? ""
            out.append(SearchHitItem(index: h.index, displayPath: dp, matchText: mt))
        }
        return out
    }

    func navigateSearchHit(_ index: Int) -> UInt64 {
        rn_navigate_search_hit(handle, index)
    }

    static func normalizeCliPath(_ raw: String) -> String {
        guard let p = raw.withCString({ rn_normalize_cli_path($0) }) else { return raw }
        defer { rn_string_free(p) }
        return String(cString: p)
    }

    static func defaultMinecraftSavesDir() -> String {
        guard let p = rn_default_minecraft_saves_dir() else { return "" }
        defer { rn_string_free(p) }
        return String(cString: p)
    }
}
