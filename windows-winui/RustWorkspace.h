#pragma once

#include "pch.h"

namespace redstone {

inline std::string toUtf8(const winrt::hstring& hs) {
    if (hs.empty()) return {};
    int needed = WideCharToMultiByte(CP_UTF8, 0, hs.c_str(), static_cast<int>(hs.size()), nullptr, 0, nullptr, nullptr);
    if (needed <= 0) return {};
    std::string out(static_cast<size_t>(needed), '\0');
    WideCharToMultiByte(CP_UTF8, 0, hs.c_str(), static_cast<int>(hs.size()), out.data(), needed, nullptr, nullptr);
    return out;
}

inline winrt::hstring toHString(const char* utf8) {
    if (!utf8 || *utf8 == '\0') return winrt::hstring{};
    int needed = MultiByteToWideChar(CP_UTF8, 0, utf8, -1, nullptr, 0);
    if (needed <= 1) return winrt::hstring{};
    std::wstring wide(static_cast<size_t>(needed - 1), L'\0');
    MultiByteToWideChar(CP_UTF8, 0, utf8, -1, wide.data(), needed - 1);
    return winrt::hstring{wide};
}

inline winrt::hstring toHString(const std::string& utf8) {
    return toHString(utf8.c_str());
}

struct NodeView {
    uint64_t id = 0;
    uint64_t parentId = 0;
    uint8_t kind = 0;
    winrt::hstring tagPrefix;
    winrt::hstring valueDisplay;
    winrt::hstring fullDisplay;
    uint8_t valueColor = 0;
    bool isScalar = false;
    bool isArray = false;
    bool isContainer = false;
    bool hasChildrenOrExpandable = false;
    bool isExpanded = false;
    bool isModified = false;
};

struct SearchHit {
    size_t index = 0;
    winrt::hstring displayPath;
    winrt::hstring matchText;
};

class RustWorkspace {
public:
    RustWorkspace() : m_handle(rn_workspace_new()) {}
    ~RustWorkspace() {
        if (m_handle) {
            rn_workspace_free(m_handle);
        }
    }

    RustWorkspace(const RustWorkspace&) = delete;
    RustWorkspace& operator=(const RustWorkspace&) = delete;

    winrt::hstring lastError() const {
        const char* err = rn_last_error(m_handle);
        return err ? toHString(err) : winrt::hstring(L"Unknown error");
    }

    uint64_t openPath(const winrt::hstring& path) {
        std::string u8 = toUtf8(path);
        return rn_open_path(m_handle, u8.c_str());
    }

    uint64_t createNewNbtFile(const winrt::hstring& path, uint8_t compId, const winrt::hstring& rootName = L"") {
        std::string p = toUtf8(path);
        std::string r = toUtf8(rootName);
        return rn_create_new_nbt_file(m_handle, p.c_str(), compId, r.c_str());
    }

    bool closeRoot(uint64_t rootId) { return rn_close_root(m_handle, rootId); }

    std::vector<uint64_t> roots() const { return takeU64(rn_roots(m_handle)); }
    std::vector<uint64_t> children(uint64_t id) const { return takeU64(rn_children(m_handle, id)); }
    uint64_t parent(uint64_t id) const { return rn_parent(m_handle, id); }

    std::optional<NodeView> nodeView(uint64_t id) const {
        RnNodeView raw{};
        if (!rn_node_view(m_handle, id, &raw)) return std::nullopt;
        NodeView v;
        v.id = raw.id;
        v.parentId = raw.parent_id;
        v.kind = raw.kind;
        v.tagPrefix = toHString(raw.tag_prefix);
        v.valueDisplay = toHString(raw.value_display);
        v.fullDisplay = toHString(raw.full_display);
        v.valueColor = raw.value_color;
        v.isScalar = raw.is_scalar;
        v.isArray = raw.is_array;
        v.isContainer = raw.is_container;
        v.hasChildrenOrExpandable = raw.has_children_or_expandable;
        v.isExpanded = raw.is_expanded;
        v.isModified = raw.is_modified;
        rn_node_view_free(&raw);
        return v;
    }

    RnCapabilities capabilities(uint64_t selectedId) const {
        return rn_capabilities(m_handle, selectedId);
    }

    bool hasUnsavedChanges() const { return rn_has_unsaved_changes(m_handle); }

    uint8_t sortMode() const { return rn_sort_mode(m_handle); }
    void setSortMode(uint8_t mode) { rn_set_sort_mode(m_handle, mode); }

    bool expandNode(uint64_t id) { return rn_expand_node(m_handle, id); }
    bool collapseNode(uint64_t id) { return rn_collapse_node(m_handle, id); }
    bool expandAll(uint64_t targetId, size_t maxDepth = 5) { return rn_expand_all(m_handle, targetId, maxDepth); }
    bool collapseAll(uint64_t targetId) { return rn_collapse_all(m_handle, targetId); }
    uint64_t refreshNode(uint64_t id) { return rn_refresh_node(m_handle, id); }

    int32_t editScalar(uint64_t id, const winrt::hstring& text) {
        std::string u8 = toUtf8(text);
        return rn_edit_scalar(m_handle, id, u8.c_str());
    }

    std::optional<winrt::hstring> arrayEditString(uint64_t id) {
        char* s = rn_array_edit_string(m_handle, id);
        if (!s) return std::nullopt;
        winrt::hstring res = toHString(s);
        rn_string_free(s);
        return res;
    }

    int32_t editArray(uint64_t id, const winrt::hstring& text) {
        std::string u8 = toUtf8(text);
        return rn_edit_array(m_handle, id, u8.c_str());
    }

    uint64_t targetContainerForNewTag(uint64_t selectedId, uint8_t tagType) const {
        return rn_target_container_for_new_tag(m_handle, selectedId, tagType);
    }

    bool containerRequiresName(uint64_t containerId) const {
        return rn_container_requires_name(m_handle, containerId);
    }

    bool validateTagName(uint64_t containerId, std::optional<winrt::hstring> curName, const winrt::hstring& candidate) {
        std::string cand = toUtf8(candidate);
        if (curName.has_value()) {
            std::string cur = toUtf8(*curName);
            return rn_validate_tag_name(m_handle, containerId, cur.c_str(), cand.c_str());
        }
        return rn_validate_tag_name(m_handle, containerId, nullptr, cand.c_str());
    }

    bool validateScalarValue(uint8_t tagType, const winrt::hstring& input) {
        std::string u8 = toUtf8(input);
        return rn_validate_scalar_value(m_handle, tagType, u8.c_str());
    }

    uint64_t createTagFromInputs(uint64_t container, uint8_t tagType, const winrt::hstring& name, bool hasName,
                                 const winrt::hstring& initVal, uint8_t listElemType) {
        std::string n = toUtf8(name);
        std::string v = toUtf8(initVal);
        return rn_create_tag_from_inputs(m_handle, container, tagType, n.c_str(), hasName, v.c_str(), listElemType);
    }

    winrt::hstring nodeTagName(uint64_t id) const { return takeStr(rn_node_tag_name(m_handle, id)); }
    winrt::hstring nodeFormatSummary(uint64_t id) const { return takeStr(rn_node_format_summary(m_handle, id)); }

    bool renameNode(uint64_t id, const winrt::hstring& newName) {
        std::string u8 = toUtf8(newName);
        return rn_rename_node(m_handle, id, u8.c_str());
    }

    bool deleteNode(uint64_t id) { return rn_delete_node(m_handle, id); }

    std::vector<uint8_t> copyNode(uint64_t id) { return takeBytes(rn_copy_node(m_handle, id)); }
    std::vector<uint8_t> cutNode(uint64_t id) { return takeBytes(rn_cut_node(m_handle, id)); }

    bool setClipboardBytes(const std::vector<uint8_t>& data) {
        if (data.empty()) return false;
        return rn_set_clipboard_bytes(m_handle, data.data(), data.size());
    }

    uint64_t pasteInto(uint64_t selectedId) { return rn_paste_into(m_handle, selectedId); }
    bool moveListItem(uint64_t id, int32_t delta) { return rn_move_list_item(m_handle, id, delta); }

    int64_t saveAll() { return rn_save_all(m_handle); }

    uint64_t saveAs(uint64_t id, const winrt::hstring& newPath, uint8_t compId) {
        std::string p = toUtf8(newPath);
        return rn_save_as(m_handle, id, p.c_str(), compId);
    }

    std::vector<SearchHit> search(const winrt::hstring& query, size_t maxResults = 2000) {
        std::string q = toUtf8(query);
        RnSearchHitArray arr = rn_search(m_handle, q.c_str(), maxResults);
        std::vector<SearchHit> out;
        out.reserve(arr.len);
        for (size_t i = 0; i < arr.len; ++i) {
            out.push_back(SearchHit{
                arr.ptr[i].index,
                toHString(arr.ptr[i].display_path),
                toHString(arr.ptr[i].match_text),
            });
        }
        rn_search_hits_free(arr);
        return out;
    }

    uint64_t navigateSearchHit(size_t index) { return rn_navigate_search_hit(m_handle, index); }

    static winrt::hstring normalizeCliPath(const winrt::hstring& raw) {
        std::string u8 = toUtf8(raw);
        return takeStr(rn_normalize_cli_path(u8.c_str()));
    }

    static winrt::hstring defaultMinecraftSavesDir() {
        return takeStr(rn_default_minecraft_saves_dir());
    }

private:
    static std::vector<uint64_t> takeU64(RnU64Array arr) {
        std::vector<uint64_t> out;
        if (arr.ptr && arr.len > 0) {
            out.assign(arr.ptr, arr.ptr + arr.len);
        }
        rn_u64_array_free(arr);
        return out;
    }

    static std::vector<uint8_t> takeBytes(RnBytes b) {
        std::vector<uint8_t> out;
        if (b.ptr && b.len > 0) {
            out.assign(b.ptr, b.ptr + b.len);
        }
        rn_bytes_free(b);
        return out;
    }

    static winrt::hstring takeStr(char* p) {
        if (!p) return {};
        winrt::hstring s = toHString(p);
        rn_string_free(p);
        return s;
    }

    RnWorkspace* m_handle = nullptr;
};

} // namespace redstone
