#pragma once

#include <QStyledItemDelegate>

class NbtItemDelegate : public QStyledItemDelegate {
    Q_OBJECT

public:
    explicit NbtItemDelegate(QObject* parent = nullptr);

    void paint(QPainter* painter, const QStyleOptionViewItem& option,
               const QModelIndex& index) const override;
    QSize sizeHint(const QStyleOptionViewItem& option,
                   const QModelIndex& index) const override;

    QWidget* createEditor(QWidget* parent, const QStyleOptionViewItem& option,
                          const QModelIndex& index) const override;
    void setEditorData(QWidget* editor, const QModelIndex& index) const override;
    void setModelData(QWidget* editor, QAbstractItemModel* model,
                      const QModelIndex& index) const override;
    void updateEditorGeometry(QWidget* editor, const QStyleOptionViewItem& option,
                              const QModelIndex& index) const override;

    /// Returns the horizontal pixel offset where the value text starts inside `option.rect`.
    int valueXOffset(const QStyleOptionViewItem& option, const QModelIndex& index) const;

private:
    QFont m_monoFont;
    QFont m_prefixFont;
};
