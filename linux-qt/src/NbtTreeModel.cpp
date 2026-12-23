#include "NbtTreeModel.h"

#include <QColor>
#include <exception>
#include <vector>

static QString toQString(const rust::String& s) {
    return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size()));
}

NbtTreeModel::NbtTreeModel(redstone::ffi::WorkspaceHandle& workspace, QObject* parent)
    : QAbstractItemModel(parent), m_ws(workspace) {}

uint64_t NbtTreeModel::nodeIdFromIndex(const QModelIndex& index) const {
    if (!index.isValid()) {
        return 0;
    }
    return static_cast<uint64_t>(index.internalId());
}

int NbtTreeModel::rowOfNode(uint64_t nodeId, uint64_t parentId) const {
    auto siblings = (parentId == 0) ? m_ws.roots() : m_ws.children(parentId);
    for (size_t i = 0; i < siblings.size(); ++i) {
        if (siblings[i] == nodeId) {
            return static_cast<int>(i);
        }
    }
    return -1;
}

QModelIndex NbtTreeModel::indexForNodeId(uint64_t nodeId) const {
    if (nodeId == 0) {
        return {};
    }
    uint64_t parentId = m_ws.parent(nodeId);
    int row = rowOfNode(nodeId, parentId);
    if (row < 0) {
        return {};
    }
    return createIndex(row, 0, static_cast<quintptr>(nodeId));
}

QModelIndex NbtTreeModel::index(int row, int column, const QModelIndex& parent) const {
    if (column != 0 || row < 0) {
        return {};
    }
    uint64_t parentId = nodeIdFromIndex(parent);
    auto kids = (parentId == 0) ? m_ws.roots() : m_ws.children(parentId);
    if (static_cast<size_t>(row) >= kids.size()) {
        return {};
    }
    return createIndex(row, 0, static_cast<quintptr>(kids[static_cast<size_t>(row)]));
}

QModelIndex NbtTreeModel::parent(const QModelIndex& index) const {
    if (!index.isValid()) {
        return {};
    }
    uint64_t id = nodeIdFromIndex(index);
    uint64_t parentId = m_ws.parent(id);
    if (parentId == 0) {
        return {};
    }
    uint64_t grandParentId = m_ws.parent(parentId);
    int parentRow = rowOfNode(parentId, grandParentId);
    if (parentRow < 0) {
        return {};
    }
    return createIndex(parentRow, 0, static_cast<quintptr>(parentId));
}

int NbtTreeModel::rowCount(const QModelIndex& parent) const {
    if (parent.column() > 0) {
        return 0;
    }
    uint64_t parentId = nodeIdFromIndex(parent);
    if (parentId == 0) {
        return static_cast<int>(m_ws.roots().size());
    }
    return static_cast<int>(m_ws.children(parentId).size());
}

int NbtTreeModel::columnCount(const QModelIndex& /*parent*/) const {
    return 1;
}

bool NbtTreeModel::hasChildren(const QModelIndex& parent) const {
    uint64_t parentId = nodeIdFromIndex(parent);
    if (parentId == 0) {
        return !m_ws.roots().empty();
    }
    try {
        auto view = m_ws.node_view(parentId);
        return view.has_children_or_expandable;
    } catch (...) {
        return false;
    }
}

bool NbtTreeModel::canFetchMore(const QModelIndex& parent) const {
    if (!parent.isValid()) {
        return false;
    }
    uint64_t parentId = nodeIdFromIndex(parent);
    try {
        auto view = m_ws.node_view(parentId);
        return view.has_children_or_expandable && !view.is_expanded && m_ws.children(parentId).empty();
    } catch (...) {
        return false;
    }
}

void NbtTreeModel::fetchMore(const QModelIndex& parent) {
    if (!parent.isValid()) {
        return;
    }
    uint64_t parentId = nodeIdFromIndex(parent);
    try {
        if (!m_ws.children(parentId).empty()) {
            return;
        }
        m_ws.expand_node(parentId);
        auto kids = m_ws.children(parentId);
        if (!kids.empty()) {
            beginInsertRows(parent, 0, static_cast<int>(kids.size()) - 1);
            endInsertRows();
        }
        emit dataChanged(parent, parent);
    } catch (const std::exception& e) {
        emit editError(QString::fromUtf8(e.what()));
    }
}

QVariant NbtTreeModel::data(const QModelIndex& index, int role) const {
    if (!index.isValid() || index.column() != 0) {
        return {};
    }
    uint64_t id = nodeIdFromIndex(index);
    try {
        auto view = m_ws.node_view(id);
        switch (role) {
            case Qt::DisplayRole:
                return toQString(view.full_display);
            case Qt::EditRole:
                return toQString(view.value_display);
            case Qt::DecorationRole:
                return iconForKind(view.kind);
            case NodeIdRole:
                return QVariant::fromValue<qulonglong>(view.id);
            case TagPrefixRole:
                return toQString(view.tag_prefix);
            case ValueDisplayRole:
                return toQString(view.value_display);
            case ValueColorRole:
                return static_cast<int>(view.value_color);
            case IsScalarRole:
                return view.is_scalar;
            case IsArrayRole:
                return view.is_array;
            case IsContainerRole:
                return view.is_container;
            case IsModifiedRole:
                return view.is_modified;
            case NodeKindRole:
                return static_cast<int>(view.kind);
            default:
                return {};
        }
    } catch (...) {
        return {};
    }
}

bool NbtTreeModel::setData(const QModelIndex& index, const QVariant& value, int role) {
    if (!index.isValid() || role != Qt::EditRole) {
        return false;
    }
    uint64_t id = nodeIdFromIndex(index);
    QByteArray utf8 = value.toString().toUtf8();
    try {
        bool changed = m_ws.edit_scalar(id, rust::Str(utf8.constData(), static_cast<size_t>(utf8.size())));
        if (changed) {
            notifyNodeChanged(id);
            auto view = m_ws.node_view(id);
            emit scalarEdited(id, toQString(view.full_display));
        }
        return true;
    } catch (const std::exception& e) {
        emit editError(QString::fromUtf8(e.what()));
        return false;
    }
}

Qt::ItemFlags NbtTreeModel::flags(const QModelIndex& index) const {
    if (!index.isValid()) {
        return Qt::NoItemFlags;
    }
    Qt::ItemFlags f = Qt::ItemIsEnabled | Qt::ItemIsSelectable;
    uint64_t id = nodeIdFromIndex(index);
    try {
        if (m_ws.node_view(id).is_scalar) {
            f |= Qt::ItemIsEditable;
        }
    } catch (...) {
    }
    return f;
}

void NbtTreeModel::notifyFullReset() {
    beginResetModel();
    endResetModel();
}

void NbtTreeModel::notifyNodeChanged(uint64_t nodeId) {
    uint64_t cur = nodeId;
    while (cur != 0) {
        QModelIndex idx = indexForNodeId(cur);
        if (idx.isValid()) {
            emit dataChanged(idx, idx);
        }
        cur = m_ws.parent(cur);
    }
}

void NbtTreeModel::notifySubtreeChanged(uint64_t /*parentId*/) {
    // Emit layoutChanged to smoothly preserve expansion & selection where possible
    emit layoutAboutToBeChanged();
    emit layoutChanged();
}

const QIcon& NbtTreeModel::iconForKind(uint8_t kind) const {
    auto it = m_iconCache.find(kind);
    if (it != m_iconCache.end()) {
        return it->second;
    }

    QString path;
    switch (kind) {
        case 0:  path = ":/icons/folder-open.png"; break;         // Directory
        case 1:  path = ":/icons/box.png"; break;                 // NbtFile
        case 2:  path = ":/icons/wooden-box.png"; break;          // RegionFile
        case 3:  path = ":/icons/wooden-box.png"; break;          // CubicRegionFile
        case 4:  path = ":/icons/box.png"; break;                 // RegionChunk
        case 5:  path = ":/icons/block.png"; break;               // BedrockDb
        case 6:  path = ":/icons/box.png"; break;                 // BedrockDbEntry
        case 11: path = ":/icons/document-attribute-b.png"; break;// Byte
        case 12: path = ":/icons/document-attribute-s.png"; break;// Short
        case 13: path = ":/icons/document-attribute-i.png"; break;// Int
        case 14: path = ":/icons/document-attribute-l.png"; break;// Long
        case 15: path = ":/icons/document-attribute-f.png"; break;// Float
        case 16: path = ":/icons/document-attribute-d.png"; break;// Double
        case 17: path = ":/icons/edit-code-b.png"; break;         // ByteArray
        case 18: path = ":/icons/edit-small-caps.png"; break;     // String
        case 19: path = ":/icons/edit-list.png"; break;           // List
        case 20: path = ":/icons/folder-open.png"; break;         // Compound
        case 21: path = ":/icons/edit-code-i.png"; break;         // IntArray
        case 22: path = ":/icons/edit-code-l.png"; break;         // LongArray
        case 23: path = ":/icons/edit-code-s.png"; break;         // ShortArray
        default: path = ":/icons/document-attribute-b.png"; break;
    }

    auto [inserted, _] = m_iconCache.emplace(kind, QIcon(path));
    return inserted->second;
}
