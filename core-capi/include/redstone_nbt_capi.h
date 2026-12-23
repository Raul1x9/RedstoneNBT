#ifndef REDSTONE_NBT_CAPI_H
#define REDSTONE_NBT_CAPI_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct RnWorkspace RnWorkspace;

typedef struct {
    uint64_t id;
    uint64_t parent_id;
    uint8_t kind;
    char* tag_prefix;
    char* value_display;
    char* full_display;
    uint8_t value_color;
    bool is_scalar;
    bool is_array;
    bool is_container;
    bool has_children_or_expandable;
    bool is_expanded;
    bool is_modified;
} RnNodeView;

typedef struct {
    bool can_edit_value;
    bool can_rename;
    bool can_delete;
    bool can_cut;
    bool can_copy;
    bool can_paste;
    bool can_move_up;
    bool can_move_down;
    bool can_refresh;
    uint16_t can_add_mask;
} RnCapabilities;

typedef struct {
    uint64_t* ptr;
    size_t len;
} RnU64Array;

typedef struct {
    uint8_t* ptr;
    size_t len;
} RnBytes;

typedef struct {
    size_t index;
    char* display_path;
    char* match_text;
} RnSearchHit;

typedef struct {
    RnSearchHit* ptr;
    size_t len;
} RnSearchHitArray;

/* Lifecycle & errors */
RnWorkspace* rn_workspace_new(void);
void rn_workspace_free(RnWorkspace* ws);
const char* rn_last_error(const RnWorkspace* ws);

/* Memory deallocation */
void rn_string_free(char* s);
void rn_node_view_free(RnNodeView* view);
void rn_u64_array_free(RnU64Array arr);
void rn_bytes_free(RnBytes bytes);
void rn_search_hits_free(RnSearchHitArray arr);

/* Opening / Creating / Closing */
uint64_t rn_open_path(RnWorkspace* ws, const char* path);
uint64_t rn_create_new_nbt_file(RnWorkspace* ws, const char* path, uint8_t compression_id, const char* root_name);
bool rn_close_root(RnWorkspace* ws, uint64_t root_id);

/* Tree inspection */
RnU64Array rn_roots(const RnWorkspace* ws);
RnU64Array rn_children(const RnWorkspace* ws, uint64_t node_id);
uint64_t rn_parent(const RnWorkspace* ws, uint64_t node_id);
bool rn_node_view(const RnWorkspace* ws, uint64_t node_id, RnNodeView* out_view);
RnCapabilities rn_capabilities(const RnWorkspace* ws, uint64_t selected_id);
bool rn_has_unsaved_changes(const RnWorkspace* ws);
char* rn_node_tag_name(const RnWorkspace* ws, uint64_t node_id);
char* rn_node_format_summary(const RnWorkspace* ws, uint64_t node_id);

/* Sorting & expansion */
uint8_t rn_sort_mode(const RnWorkspace* ws);
void rn_set_sort_mode(RnWorkspace* ws, uint8_t mode);
bool rn_expand_node(RnWorkspace* ws, uint64_t node_id);
bool rn_collapse_node(RnWorkspace* ws, uint64_t node_id);
bool rn_expand_all(RnWorkspace* ws, uint64_t target_id, size_t max_depth);
bool rn_collapse_all(RnWorkspace* ws, uint64_t target_id);
uint64_t rn_refresh_node(RnWorkspace* ws, uint64_t node_id);

/* Editing & validation */
int32_t rn_edit_scalar(RnWorkspace* ws, uint64_t node_id, const char* text); /* -1=err, 0=unchanged, 1=changed */
char* rn_array_edit_string(RnWorkspace* ws, uint64_t node_id);
int32_t rn_edit_array(RnWorkspace* ws, uint64_t node_id, const char* text); /* -1=err, 0=unchanged, 1=changed */
uint64_t rn_target_container_for_new_tag(const RnWorkspace* ws, uint64_t selected_id, uint8_t tag_type);
bool rn_container_requires_name(const RnWorkspace* ws, uint64_t container_id);
bool rn_validate_tag_name(RnWorkspace* ws, uint64_t container_id, const char* current_name, const char* candidate);
bool rn_validate_scalar_value(RnWorkspace* ws, uint8_t tag_type, const char* input);
uint64_t rn_create_tag_from_inputs(RnWorkspace* ws,
                                   uint64_t target_container,
                                   uint8_t tag_type,
                                   const char* name,
                                   bool has_name,
                                   const char* initial_value,
                                   uint8_t list_elem_type);
bool rn_rename_node(RnWorkspace* ws, uint64_t node_id, const char* new_name);
bool rn_delete_node(RnWorkspace* ws, uint64_t node_id);

/* Clipboard & reorder */
RnBytes rn_copy_node(RnWorkspace* ws, uint64_t node_id);
RnBytes rn_cut_node(RnWorkspace* ws, uint64_t node_id);
bool rn_set_clipboard_bytes(RnWorkspace* ws, const uint8_t* ptr, size_t len);
uint64_t rn_paste_into(RnWorkspace* ws, uint64_t selected_id);
bool rn_move_list_item(RnWorkspace* ws, uint64_t node_id, int32_t delta);

/* Saving */
int64_t rn_save_all(RnWorkspace* ws); /* -1=err, >=0 saved count */
uint64_t rn_save_as(RnWorkspace* ws, uint64_t node_id, const char* new_path, uint8_t compression_id);

/* Search */
RnSearchHitArray rn_search(RnWorkspace* ws, const char* query, size_t max_results);
uint64_t rn_navigate_search_hit(RnWorkspace* ws, size_t hit_index);

/* Utilities */
char* rn_normalize_cli_path(const char* raw);
char* rn_default_minecraft_saves_dir(void);

#ifdef __cplusplus
}
#endif

#endif /* REDSTONE_NBT_CAPI_H */
