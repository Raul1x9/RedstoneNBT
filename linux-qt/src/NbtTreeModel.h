#pragma once

#include <QAbstractItemModel>
#include <QIcon>
#include <cstdint>
#include <unordered_map>

#include "redstone_nbt_ffi.h"

class NbtTreeModel : public QAbstractItemModel {
    Q_OBJECT

public:
    enum CustomRoles {
        NodeIdRole = Qt::UserRole + 1,
        TagPrefixRole,
        ValueDisplayRole,
        ValueColorRole,
        IsScalarRole,
        IsArrayRole,
        IsContainerRole,
        IsModifiedRole,
        NodeKindRole,
    };

    explicit NbtTreeModel(redstone::ffi::WorkspaceHandle& workspace, QObject* parent = nullptr);

    QModelIndex index(int row, int column, const QModelIndex& parent = QModelIndex()) const override;
    QModelIndex parent(const QModelIndex& index) const override;
    int rowCount(const QModelIndex& parent = QModelIndex()) const override;
    int columnCount(const QModelIndex& parent = QModelIndex()) const override;
    QVariant data(const QModelIndex& index, int role = Qt::DisplayRole) const override;
    bool setData(const QModelIndex& index, const QVariant& value, int role = Qt::EditRole) override;
    Qt::ItemFlags flags(const QModelIndex& index) const override;

    bool hasChildren(const QModelIndex& parent = QModelIndex()) const override;
    bool canFetchMore(const QModelIndex& parent) const override;
    void fetchMore(const QModelIndex& parent) override;

    uint64_t nodeIdFromIndex(const QModelIndex& index) const;
    QModelIndex indexForNodeId(uint64_t nodeId) const;

    void notifyFullReset();
    void notifyNodeChanged(uint64_t nodeId);
    void notifySubtreeChanged(uint64_t parentId);

signals:
    void scalarEdited(uint64_t nodeId, const QString& display);
    void editError(const QString& message);

private:
    const QIcon& iconForKind(uint8_t kind) const;
    int rowOfNode(uint64_t nodeId, uint64_t parentId) const;

    redstone::ffi::WorkspaceHandle& m_ws;
    mutable std::unordered_map<uint8_t, QIcon> m_iconCache;
};
