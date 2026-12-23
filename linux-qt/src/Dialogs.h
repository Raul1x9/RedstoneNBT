#pragma once

#include <QComboBox>
#include <QDialog>
#include <QDialogButtonBox>
#include <QLabel>
#include <QLineEdit>
#include <QPlainTextEdit>
#include <cstdint>

#include "redstone_nbt_ffi.h"

class CreateTagDialog : public QDialog {
    Q_OBJECT

public:
    CreateTagDialog(const redstone::ffi::WorkspaceHandle& ws,
                    uint64_t targetContainerId,
                    uint8_t tagType,
                    bool hasName,
                    QWidget* parent = nullptr);

    QString resultName() const;
    QString resultValue() const;
    uint8_t resultListElementType() const;

private slots:
    void validate();

private:
    const redstone::ffi::WorkspaceHandle& m_ws;
    uint64_t m_targetContainerId;
    uint8_t m_tagType;
    bool m_hasName;
    bool m_isScalar;

    QLineEdit* m_nameEdit = nullptr;
    QLineEdit* m_valueEdit = nullptr;
    QComboBox* m_listTypeCombo = nullptr;
    QLabel* m_errorLabel = nullptr;
    QDialogButtonBox* m_buttons = nullptr;
};

class RenameTagDialog : public QDialog {
    Q_OBJECT

public:
    RenameTagDialog(const redstone::ffi::WorkspaceHandle& ws,
                    uint64_t parentContainerId,
                    const QString& currentName,
                    bool allowEmpty,
                    QWidget* parent = nullptr);

    QString resultName() const;

private slots:
    void validate();

private:
    const redstone::ffi::WorkspaceHandle& m_ws;
    uint64_t m_parentContainerId;
    QString m_currentName;
    bool m_allowEmpty;

    QLineEdit* m_nameEdit = nullptr;
    QLabel* m_errorLabel = nullptr;
    QDialogButtonBox* m_buttons = nullptr;
};

class EditArrayDialog : public QDialog {
    Q_OBJECT

public:
    EditArrayDialog(const QString& title,
                    const QString& subtitle,
                    const QString& initialData,
                    QWidget* parent = nullptr);

    QString resultData() const;

private:
    QPlainTextEdit* m_editor = nullptr;
};

class AboutDialog : public QDialog {
    Q_OBJECT

public:
    explicit AboutDialog(QWidget* parent = nullptr);
};
