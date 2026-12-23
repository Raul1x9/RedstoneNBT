#include "Dialogs.h"

#include <QFontDatabase>
#include <QHBoxLayout>
#include <QPixmap>
#include <QPushButton>
#include <QVBoxLayout>
#include <exception>

static QString tagTypeDisplayName(uint8_t t) {
    switch (t) {
        case 1:  return "TAG_BYTE";
        case 2:  return "TAG_SHORT";
        case 3:  return "TAG_INT";
        case 4:  return "TAG_LONG";
        case 5:  return "TAG_FLOAT";
        case 6:  return "TAG_DOUBLE";
        case 7:  return "TAG_BYTE_ARRAY";
        case 8:  return "TAG_STRING";
        case 9:  return "TAG_LIST";
        case 10: return "TAG_COMPOUND";
        case 11: return "TAG_INT_ARRAY";
        case 12: return "TAG_LONG_ARRAY";
        case 13: return "TAG_SHORT_ARRAY";
        default: return "TAG";
    }
}

CreateTagDialog::CreateTagDialog(const redstone::ffi::WorkspaceHandle& ws,
                                 uint64_t targetContainerId,
                                 uint8_t tagType,
                                 bool hasName,
                                 QWidget* parent)
    : QDialog(parent),
      m_ws(ws),
      m_targetContainerId(targetContainerId),
      m_tagType(tagType),
      m_hasName(hasName),
      m_isScalar((tagType >= 1 && tagType <= 6) || tagType == 8) {
    setWindowTitle(QString("Add %1").arg(tagTypeDisplayName(tagType)));
    setMinimumWidth(380);

    auto* layout = new QVBoxLayout(this);
    layout->setSpacing(10);
    layout->setContentsMargins(16, 16, 16, 16);

    auto* titleLbl = new QLabel(QString("Add %1").arg(tagTypeDisplayName(tagType)), this);
    QFont tf = titleLbl->font();
    tf.setPointSize(tf.pointSize() + 2);
    tf.setBold(true);
    titleLbl->setFont(tf);
    layout->addWidget(titleLbl);

    if (m_hasName) {
        layout->addWidget(new QLabel("Tag Name:", this));
        m_nameEdit = new QLineEdit(this);
        m_nameEdit->setPlaceholderText("Enter unique tag name...");
        connect(m_nameEdit, &QLineEdit::textChanged, this, &CreateTagDialog::validate);
        layout->addWidget(m_nameEdit);
    }

    if (m_isScalar) {
        layout->addWidget(new QLabel("Initial Value:", this));
        m_valueEdit = new QLineEdit(this);
        if (m_tagType == 5 || m_tagType == 6) {
            m_valueEdit->setText("0.0");
        } else if (m_tagType == 8) {
            m_valueEdit->setText("");
        } else {
            m_valueEdit->setText("0");
        }
        connect(m_valueEdit, &QLineEdit::textChanged, this, &CreateTagDialog::validate);
        layout->addWidget(m_valueEdit);
    }

    if (m_tagType == 9) {
        layout->addWidget(new QLabel("List Element Type:", this));
        m_listTypeCombo = new QComboBox(this);
        const std::pair<const char*, uint8_t> items[] = {
            {"Compound (TAG_COMPOUND)", 10},
            {"String (TAG_STRING)", 8},
            {"Int (TAG_INT)", 3},
            {"Double (TAG_DOUBLE)", 6},
            {"Float (TAG_FLOAT)", 5},
            {"Byte (TAG_BYTE)", 1},
            {"Short (TAG_SHORT)", 2},
            {"Long (TAG_LONG)", 4},
            {"Byte Array (TAG_BYTE_ARRAY)", 7},
            {"Int Array (TAG_INT_ARRAY)", 11},
            {"Long Array (TAG_LONG_ARRAY)", 12},
            {"List (TAG_LIST)", 9},
        };
        for (const auto& [label, id] : items) {
            m_listTypeCombo->addItem(label, static_cast<int>(id));
        }
        layout->addWidget(m_listTypeCombo);
    }

    m_errorLabel = new QLabel(this);
    m_errorLabel->setStyleSheet("color: #F85149; font-size: 11px;");
    m_errorLabel->setWordWrap(true);
    m_errorLabel->hide();
    layout->addWidget(m_errorLabel);

    m_buttons = new QDialogButtonBox(QDialogButtonBox::Ok | QDialogButtonBox::Cancel, this);
    connect(m_buttons, &QDialogButtonBox::accepted, this, &QDialog::accept);
    connect(m_buttons, &QDialogButtonBox::rejected, this, &QDialog::reject);
    layout->addWidget(m_buttons);

    validate();
    if (m_nameEdit) {
        m_nameEdit->setFocus();
    } else if (m_valueEdit) {
        m_valueEdit->setFocus();
        m_valueEdit->selectAll();
    }
}

QString CreateTagDialog::resultName() const {
    return m_nameEdit ? m_nameEdit->text().trimmed() : QString();
}

QString CreateTagDialog::resultValue() const {
    return m_valueEdit ? m_valueEdit->text() : QString();
}

uint8_t CreateTagDialog::resultListElementType() const {
    if (!m_listTypeCombo) return 10;
    return static_cast<uint8_t>(m_listTypeCombo->currentData().toInt());
}

void CreateTagDialog::validate() {
    bool ok = true;
    QString err;

    if (m_hasName && m_nameEdit) {
        QByteArray cand = m_nameEdit->text().toUtf8();
        try {
            m_ws.validate_tag_name(
                m_targetContainerId,
                rust::Str("", 0),
                false,
                rust::Str(cand.constData(), static_cast<size_t>(cand.size())));
        } catch (const std::exception& e) {
            ok = false;
            err = QString::fromUtf8(e.what());
        }
    }

    if (ok && m_isScalar && m_valueEdit) {
        QByteArray val = m_valueEdit->text().toUtf8();
        try {
            redstone::ffi::validate_scalar_value(
                m_tagType,
                rust::Str(val.constData(), static_cast<size_t>(val.size())));
        } catch (const std::exception& e) {
            ok = false;
            err = QString::fromUtf8(e.what());
        }
    }

    m_errorLabel->setText(err);
    m_errorLabel->setVisible(!ok);
    if (auto* okBtn = m_buttons->button(QDialogButtonBox::Ok)) {
        okBtn->setEnabled(ok);
    }
}

RenameTagDialog::RenameTagDialog(const redstone::ffi::WorkspaceHandle& ws,
                                 uint64_t parentContainerId,
                                 const QString& currentName,
                                 bool allowEmpty,
                                 QWidget* parent)
    : QDialog(parent),
      m_ws(ws),
      m_parentContainerId(parentContainerId),
      m_currentName(currentName),
      m_allowEmpty(allowEmpty) {
    setWindowTitle("Rename Tag");
    setMinimumWidth(360);

    auto* layout = new QVBoxLayout(this);
    layout->setSpacing(10);
    layout->setContentsMargins(16, 16, 16, 16);

    layout->addWidget(new QLabel(allowEmpty ? "New Root Name (may be empty):" : "New Tag Name:", this));

    m_nameEdit = new QLineEdit(currentName, this);
    m_nameEdit->selectAll();
    connect(m_nameEdit, &QLineEdit::textChanged, this, &RenameTagDialog::validate);
    layout->addWidget(m_nameEdit);

    m_errorLabel = new QLabel(this);
    m_errorLabel->setStyleSheet("color: #F85149; font-size: 11px;");
    m_errorLabel->setWordWrap(true);
    m_errorLabel->hide();
    layout->addWidget(m_errorLabel);

    m_buttons = new QDialogButtonBox(QDialogButtonBox::Ok | QDialogButtonBox::Cancel, this);
    connect(m_buttons, &QDialogButtonBox::accepted, this, &QDialog::accept);
    connect(m_buttons, &QDialogButtonBox::rejected, this, &QDialog::reject);
    layout->addWidget(m_buttons);

    validate();
    m_nameEdit->setFocus();
}

QString RenameTagDialog::resultName() const {
    return m_nameEdit->text().trimmed();
}

void RenameTagDialog::validate() {
    bool ok = true;
    QString err;

    if (!m_allowEmpty) {
        QByteArray cur = m_currentName.toUtf8();
        QByteArray cand = m_nameEdit->text().toUtf8();
        try {
            m_ws.validate_tag_name(
                m_parentContainerId,
                rust::Str(cur.constData(), static_cast<size_t>(cur.size())),
                true,
                rust::Str(cand.constData(), static_cast<size_t>(cand.size())));
        } catch (const std::exception& e) {
            ok = false;
            err = QString::fromUtf8(e.what());
        }
    }

    m_errorLabel->setText(err);
    m_errorLabel->setVisible(!ok);
    if (auto* okBtn = m_buttons->button(QDialogButtonBox::Ok)) {
        okBtn->setEnabled(ok);
    }
}

EditArrayDialog::EditArrayDialog(const QString& title,
                                 const QString& subtitle,
                                 const QString& initialData,
                                 QWidget* parent)
    : QDialog(parent) {
    setWindowTitle(title);
    resize(560, 360);

    auto* layout = new QVBoxLayout(this);
    layout->setSpacing(10);
    layout->setContentsMargins(16, 16, 16, 16);

    auto* titleLbl = new QLabel(title, this);
    QFont tf = titleLbl->font();
    tf.setPointSize(tf.pointSize() + 2);
    tf.setBold(true);
    titleLbl->setFont(tf);
    layout->addWidget(titleLbl);

    auto* subLbl = new QLabel(subtitle, this);
    subLbl->setStyleSheet("color: #8B949E;");
    subLbl->setWordWrap(true);
    layout->addWidget(subLbl);

    m_editor = new QPlainTextEdit(initialData, this);
    m_editor->setFont(QFontDatabase::systemFont(QFontDatabase::FixedFont));
    layout->addWidget(m_editor, 1);

    auto* buttons = new QDialogButtonBox(QDialogButtonBox::Ok | QDialogButtonBox::Cancel, this);
    connect(buttons, &QDialogButtonBox::accepted, this, &QDialog::accept);
    connect(buttons, &QDialogButtonBox::rejected, this, &QDialog::reject);
    layout->addWidget(buttons);
}

QString EditArrayDialog::resultData() const {
    return m_editor->toPlainText();
}

AboutDialog::AboutDialog(QWidget* parent)
    : QDialog(parent) {
    setWindowTitle("About Redstone NBT");
    setFixedSize(470, 310);

    auto* layout = new QVBoxLayout(this);
    layout->setSpacing(8);
    layout->setContentsMargins(24, 20, 24, 20);
    layout->setAlignment(Qt::AlignCenter);

    auto* iconLbl = new QLabel(this);
    iconLbl->setPixmap(QPixmap(":/icons/redstone-nbt-256.png").scaled(56, 56, Qt::KeepAspectRatio, Qt::SmoothTransformation));
    iconLbl->setAlignment(Qt::AlignCenter);
    layout->addWidget(iconLbl);

    auto* nameLbl = new QLabel("Redstone NBT", this);
    QFont nf = nameLbl->font();
    nf.setPointSize(16);
    nf.setBold(true);
    nameLbl->setFont(nf);
    nameLbl->setAlignment(Qt::AlignCenter);
    layout->addWidget(nameLbl);

    auto* verLbl = new QLabel("Version 2.0.0", this);
    verLbl->setStyleSheet("color: #79C0FF; font-weight: bold;");
    verLbl->setAlignment(Qt::AlignCenter);
    layout->addWidget(verLbl);

    auto* descLbl = new QLabel(
        "Minecraft NBT & World Editor for Java and Bedrock Edition.\n"
        "Based on Justin Aquadro's NBTExplorer.\n"
        "GNU GPLv3 — Copyright © 2026 Raul1x9",
        this);
    descLbl->setAlignment(Qt::AlignCenter);
    descLbl->setWordWrap(true);
    descLbl->setStyleSheet("color: #A0A8B4; font-size: 11px;");
    layout->addWidget(descLbl);

    auto* closeBtn = new QPushButton("Close", this);
    closeBtn->setFixedWidth(90);
    connect(closeBtn, &QPushButton::clicked, this, &QDialog::accept);
    layout->addWidget(closeBtn, 0, Qt::AlignCenter);
}
