#include "NbtItemDelegate.h"
#include "NbtTreeModel.h"

#include <QApplication>
#include <QFontDatabase>
#include <QLineEdit>
#include <QPainter>

static constexpr int kIconSize = 16;
static constexpr int kLeftPad = 4;
static constexpr int kIconGap = 6;
static constexpr int kRowHeight = 24;

static QColor colorForValueBucket(int bucket) {
    switch (bucket) {
        case 1:  return QColor("#79C0FF"); // Number: Soft Cyan/Blue
        case 2:  return QColor("#A8D18D"); // String: Soft Sage Green
        case 3:  return QColor("#D2A8FF"); // Array: Soft Lavender
        case 4:  return QColor("#8B949E"); // Container: Muted Gray
        default: return QColor("#E1E4EA"); // Default: Neutral Silver
    }
}

NbtItemDelegate::NbtItemDelegate(QObject* parent)
    : QStyledItemDelegate(parent) {
    m_monoFont = QFontDatabase::systemFont(QFontDatabase::FixedFont);
    if (m_monoFont.pointSize() <= 0) {
        m_monoFont.setPointSize(10);
    }
    m_prefixFont = QApplication::font();
    m_prefixFont.setWeight(QFont::DemiBold);
}

int NbtItemDelegate::valueXOffset(const QStyleOptionViewItem& option, const QModelIndex& index) const {
    int x = option.rect.left() + kLeftPad + kIconSize + kIconGap;
    QString prefix = index.data(NbtTreeModel::TagPrefixRole).toString();
    if (!prefix.isEmpty()) {
        QFontMetrics fm(m_prefixFont);
        x += fm.horizontalAdvance(prefix);
    }
    return x;
}

void NbtItemDelegate::paint(QPainter* painter, const QStyleOptionViewItem& option,
                            const QModelIndex& index) const {
    painter->save();

    QRect r = option.rect;
    if (option.state & QStyle::State_Selected) {
        painter->fillRect(r, QColor("#264468"));
    } else if (option.state & QStyle::State_MouseOver) {
        painter->fillRect(r, QColor("#26292E"));
    }

    int x = r.left() + kLeftPad;
    int iconY = r.top() + (r.height() - kIconSize) / 2;

    QIcon icon = index.data(Qt::DecorationRole).value<QIcon>();
    if (!icon.isNull()) {
        icon.paint(painter, QRect(x, iconY, kIconSize, kIconSize));
    }
    x += kIconSize + kIconGap;

    QString prefix = index.data(NbtTreeModel::TagPrefixRole).toString();
    if (!prefix.isEmpty()) {
        painter->setFont(m_prefixFont);
        painter->setPen(QColor("#D8DEE9"));
        QFontMetrics fm(m_prefixFont);
        int pw = fm.horizontalAdvance(prefix);
        painter->drawText(QRect(x, r.top(), pw + 2, r.height()),
                          Qt::AlignVCenter | Qt::AlignLeft, prefix);
        x += pw;
    }

    QString valText = index.data(NbtTreeModel::ValueDisplayRole).toString();
    bool isModified = index.data(NbtTreeModel::IsModifiedRole).toBool();
    int colorBucket = index.data(NbtTreeModel::ValueColorRole).toInt();

    painter->setFont(m_monoFont);
    painter->setPen(colorForValueBucket(colorBucket));
    QRect valRect(x, r.top(), std::max(0, r.right() - x - 4), r.height());
    QString elided = QFontMetrics(m_monoFont).elidedText(valText, Qt::ElideRight, valRect.width());
    painter->drawText(valRect, Qt::AlignVCenter | Qt::AlignLeft, elided);

    // Subtle modified indicator dot for root/file/chunk nodes
    if (isModified && index.data(NbtTreeModel::NodeKindRole).toInt() <= 6) {
        int textEnd = x + QFontMetrics(m_monoFont).horizontalAdvance(elided) + 8;
        if (textEnd + 8 < r.right()) {
            painter->setBrush(QColor("#79C0FF"));
            painter->setPen(Qt::NoPen);
            painter->drawEllipse(QPoint(textEnd, r.center().y()), 3, 3);
        }
    }

    painter->restore();
}

QSize NbtItemDelegate::sizeHint(const QStyleOptionViewItem& option,
                                const QModelIndex& index) const {
    int width = kLeftPad + kIconSize + kIconGap + 16;
    QString prefix = index.data(NbtTreeModel::TagPrefixRole).toString();
    if (!prefix.isEmpty()) {
        width += QFontMetrics(m_prefixFont).horizontalAdvance(prefix);
    }
    QString valText = index.data(NbtTreeModel::ValueDisplayRole).toString();
    width += QFontMetrics(m_monoFont).horizontalAdvance(valText);
    return QSize(std::max(width, option.rect.width()), kRowHeight);
}

QWidget* NbtItemDelegate::createEditor(QWidget* parent, const QStyleOptionViewItem& /*option*/,
                                       const QModelIndex& /*index*/) const {
    auto* edit = new QLineEdit(parent);
    edit->setFont(m_monoFont);
    edit->setFrame(true);
    edit->setStyleSheet(
        "QLineEdit {"
        "  background-color: #141517;"
        "  color: #ECEFF4;"
        "  border: 1px solid #388BFD;"
        "  border-radius: 2px;"
        "  padding: 1px 4px;"
        "}"
    );
    return edit;
}

void NbtItemDelegate::setEditorData(QWidget* editor, const QModelIndex& index) const {
    if (auto* edit = qobject_cast<QLineEdit*>(editor)) {
        edit->setText(index.data(Qt::EditRole).toString());
        edit->selectAll();
    }
}

void NbtItemDelegate::setModelData(QWidget* editor, QAbstractItemModel* model,
                                   const QModelIndex& index) const {
    if (auto* edit = qobject_cast<QLineEdit*>(editor)) {
        model->setData(index, edit->text(), Qt::EditRole);
    }
}

void NbtItemDelegate::updateEditorGeometry(QWidget* editor, const QStyleOptionViewItem& option,
                                           const QModelIndex& index) const {
    int x = valueXOffset(option, index);
    int w = std::max(140, option.rect.right() - x - 4);
    editor->setGeometry(QRect(x, option.rect.top() + 1, w, option.rect.height() - 2));
}
