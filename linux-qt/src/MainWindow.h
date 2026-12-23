#pragma once

#include <QAction>
#include <QActionGroup>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QMainWindow>
#include <QProgressBar>
#include <QSplitter>
#include <QStackedWidget>
#include <QToolBar>
#include <QTreeView>
#include <array>
#include <cstdint>

#include "NbtItemDelegate.h"
#include "NbtTreeModel.h"
#include "redstone_nbt_ffi.h"

class MainWindow : public QMainWindow {
    Q_OBJECT

public:
    explicit MainWindow(QWidget* parent = nullptr);

    void openPathFromCli(const QString& rawPath);

protected:
    void dragEnterEvent(QDragEnterEvent* event) override;
    void dropEvent(QDropEvent* event) override;
    void closeEvent(QCloseEvent* event) override;
    bool eventFilter(QObject* watched, QEvent* event) override;

private slots:
    // File
    void onNewFile();
    void onOpenFile();
    void onOpenFolder();
    void onOpenMinecraftSaves();
    void onCloseRoot();
    void onSaveAll();
    void onSaveAs();
    void onRefresh();

    // Edit
    void onCut();
    void onCopy();
    void onPaste();
    void onRename();
    void onEditValue();
    void onDelete();
    void onMoveUp();
    void onMoveDown();
    void onAddTag(uint8_t tagType);

    // Search
    void onFocusSearch();
    void onRunSearch();
    void onFindNext();
    void onSearchResultActivated(QListWidgetItem* item);
    void onCloseSearchResults();

    // View
    void onSetSortMode(uint8_t mode);
    void onExpandAll();
    void onCollapseAll();

    // Help
    void onAbout();

    // Tree interactions
    void onSelectionChanged();
    void onTreeClicked(const QModelIndex& index);
    void onTreeDoubleClicked(const QModelIndex& index);
    void onTreeContextMenu(const QPoint& pos);
    void onTreeCollapsed(const QModelIndex& index);

private:
    void setupMenus();
    void setupToolbar();
    void setupCentralWorkspace();
    void setupStatusBar();
    void applyDarkTheme();

    uint64_t selectedNodeId() const;
    void selectAndRevealNode(uint64_t nodeId);
    void updateToolStates();
    void updateEmptyState();
    void syncFromOsClipboard();
    void writeToOsClipboard(const rust::Vec<uint8_t>& bytes);
    void setStatus(const QString& msg);

    rust::Box<redstone::ffi::WorkspaceHandle> m_ws;
    NbtTreeModel* m_model = nullptr;
    NbtItemDelegate* m_delegate = nullptr;

    QSplitter* m_splitter = nullptr;
    QStackedWidget* m_leftStack = nullptr;
    QTreeView* m_treeView = nullptr;
    QWidget* m_emptyDropWidget = nullptr;

    // Search panel
    QWidget* m_searchPanel = nullptr;
    QLabel* m_searchHeader = nullptr;
    QListWidget* m_searchList = nullptr;
    QLineEdit* m_searchEdit = nullptr;
    QProgressBar* m_searchSpinner = nullptr;
    int m_searchCursor = -1;

    // Status bar
    QLabel* m_statusLabel = nullptr;
    QLabel* m_formatLabel = nullptr;

    // Actions (for dynamic enable/disable)
    QAction* m_actSaveAll = nullptr;
    QAction* m_actSaveAs = nullptr;
    QAction* m_actRefresh = nullptr;
    QAction* m_actCloseRoot = nullptr;
    QAction* m_actCut = nullptr;
    QAction* m_actCopy = nullptr;
    QAction* m_actPaste = nullptr;
    QAction* m_actRename = nullptr;
    QAction* m_actEditValue = nullptr;
    QAction* m_actDelete = nullptr;
    QAction* m_actMoveUp = nullptr;
    QAction* m_actMoveDown = nullptr;
    QAction* m_actFindNext = nullptr;

    std::array<QAction*, 14> m_addTagActions{};
    QActionGroup* m_sortGroup = nullptr;
};
