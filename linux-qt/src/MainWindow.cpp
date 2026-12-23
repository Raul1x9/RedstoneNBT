#include "MainWindow.h"
#include "Dialogs.h"

#include <QApplication>
#include <QClipboard>
#include <QCloseEvent>
#include <QDir>
#include <QDragEnterEvent>
#include <QDropEvent>
#include <QFileDialog>
#include <QFileInfo>
#include <QHBoxLayout>
#include <QHeaderView>
#include <QKeyEvent>
#include <QMenu>
#include <QMenuBar>
#include <QMessageBox>
#include <QMimeData>
#include <QMouseEvent>
#include <QPushButton>
#include <QStatusBar>
#include <QUrl>
#include <QVBoxLayout>
#include <exception>

static constexpr const char* kClipboardMimeType = "application/x-redstone-nbt";

static QString toQStr(const rust::String& s) {
    return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size()));
}

static rust::Str toRustStr(const QByteArray& ba) {
    return rust::Str(ba.constData(), static_cast<size_t>(ba.size()));
}

MainWindow::MainWindow(QWidget* parent)
    : QMainWindow(parent),
      m_ws(redstone::ffi::new_workspace()) {
    setWindowTitle("Redstone NBT");
    setWindowIcon(QIcon(":/icons/redstone-nbt.png"));
    resize(1100, 700);
    setAcceptDrops(true);

    m_model = new NbtTreeModel(*m_ws, this);
    m_delegate = new NbtItemDelegate(this);

    connect(m_model, &NbtTreeModel::scalarEdited, this,
            [this](uint64_t /*id*/, const QString& display) {
                setStatus(QString("Updated value: %1").arg(display));
                updateToolStates();
            });
    connect(m_model, &NbtTreeModel::editError, this,
            [this](const QString& msg) {
                setStatus(QString("Error: %1").arg(msg));
            });

    setupMenus();
    setupToolbar();
    setupCentralWorkspace();
    setupStatusBar();
    applyDarkTheme();

    setStatus("Ready");
    updateEmptyState();
    updateToolStates();
}

void MainWindow::setupMenus() {
    // ---- File Menu ----
    auto* fileMenu = menuBar()->addMenu("&File");
    auto* actNew = fileMenu->addAction(QIcon(":/icons/document-24.png"), "&New NBT File...", this, &MainWindow::onNewFile);
    actNew->setShortcut(QKeySequence::New);

    auto* actOpen = fileMenu->addAction(QIcon(":/icons/folder-open-document.png"), "&Open...", this, &MainWindow::onOpenFile);
    actOpen->setShortcut(QKeySequence::Open);

    auto* actOpenFolder = fileMenu->addAction(QIcon(":/icons/folder-open.png"), "Open &Folder...", this, &MainWindow::onOpenFolder);
    actOpenFolder->setShortcut(QKeySequence("Ctrl+Shift+O"));

    fileMenu->addAction("Open Minecraft Save Folder", this, &MainWindow::onOpenMinecraftSaves);
    m_actCloseRoot = fileMenu->addAction("Close Selected Root", this, &MainWindow::onCloseRoot);
    m_actCloseRoot->setShortcut(QKeySequence("Ctrl+W"));

    fileMenu->addSeparator();
    m_actSaveAll = fileMenu->addAction(QIcon(":/icons/disk.png"), "&Save All", this, &MainWindow::onSaveAll);
    m_actSaveAll->setShortcut(QKeySequence::Save);

    m_actSaveAs = fileMenu->addAction("Save &As...", this, &MainWindow::onSaveAs);
    m_actSaveAs->setShortcut(QKeySequence("Ctrl+Shift+S"));

    m_actRefresh = fileMenu->addAction(QIcon(":/icons/arrow-circle-double-135.png"), "&Refresh", this, &MainWindow::onRefresh);
    m_actRefresh->setShortcut(QKeySequence::Refresh);

    fileMenu->addSeparator();
    auto* actExit = fileMenu->addAction("E&xit", this, &QWidget::close);
    actExit->setShortcut(QKeySequence("Alt+F4"));

    // ---- Edit Menu ----
    auto* editMenu = menuBar()->addMenu("&Edit");
    m_actCut = editMenu->addAction(QIcon(":/icons/scissors.png"), "Cu&t", this, &MainWindow::onCut);
    m_actCut->setShortcut(QKeySequence::Cut);

    m_actCopy = editMenu->addAction(QIcon(":/icons/document-copy.png"), "&Copy", this, &MainWindow::onCopy);
    m_actCopy->setShortcut(QKeySequence::Copy);

    m_actPaste = editMenu->addAction(QIcon(":/icons/clipboard-paste.png"), "&Paste", this, &MainWindow::onPaste);
    m_actPaste->setShortcut(QKeySequence::Paste);

    editMenu->addSeparator();
    m_actRename = editMenu->addAction(QIcon(":/icons/edit-replace.png"), "&Rename", this, &MainWindow::onRename);
    m_actRename->setShortcuts({QKeySequence("Ctrl+R"), QKeySequence(Qt::Key_F2)});

    m_actEditValue = editMenu->addAction(QIcon(":/icons/pencil.png"), "&Edit Value", this, &MainWindow::onEditValue);
    m_actEditValue->setShortcut(QKeySequence("Ctrl+E"));

    m_actDelete = editMenu->addAction(QIcon(":/icons/cross.png"), "&Delete", this, &MainWindow::onDelete);
    m_actDelete->setShortcut(QKeySequence::Delete);

    editMenu->addSeparator();
    m_actMoveUp = editMenu->addAction("Move &Up", this, &MainWindow::onMoveUp);
    m_actMoveUp->setShortcut(QKeySequence("Ctrl+Up"));

    m_actMoveDown = editMenu->addAction("Move Dow&n", this, &MainWindow::onMoveDown);
    m_actMoveDown->setShortcut(QKeySequence("Ctrl+Down"));

    // ---- Search Menu ----
    auto* searchMenu = menuBar()->addMenu("&Search");
    auto* actFind = searchMenu->addAction(QIcon(":/icons/binocular.png"), "&Find...", this, &MainWindow::onFocusSearch);
    actFind->setShortcut(QKeySequence::Find);

    m_actFindNext = searchMenu->addAction(QIcon(":/icons/binocular--arrow.png"), "Find &Next", this, &MainWindow::onFindNext);
    m_actFindNext->setShortcut(QKeySequence(Qt::Key_F3));

    // ---- View Menu ----
    auto* viewMenu = menuBar()->addMenu("&View");
    auto* sortMenu = viewMenu->addMenu("&Sort Order");
    m_sortGroup = new QActionGroup(this);
    m_sortGroup->setExclusive(true);

    const std::pair<const char*, uint8_t> sortModes[] = {
        {"Group Containers First (Default)", 0},
        {"Alphabetical (A to Z)", 1},
        {"By Tag Type", 2},
        {"File Order (Original)", 3},
    };
    for (const auto& [label, mode] : sortModes) {
        auto* a = sortMenu->addAction(label);
        a->setCheckable(true);
        if (mode == 0) a->setChecked(true);
        m_sortGroup->addAction(a);
        connect(a, &QAction::triggered, this, [this, mode]() { onSetSortMode(mode); });
    }

    viewMenu->addSeparator();
    viewMenu->addAction("&Expand All", this, &MainWindow::onExpandAll);
    viewMenu->addAction("&Collapse All", this, &MainWindow::onCollapseAll);

    // ---- Help Menu ----
    auto* helpMenu = menuBar()->addMenu("&Help");
    helpMenu->addAction("&About Redstone NBT", this, &MainWindow::onAbout);
}

void MainWindow::setupToolbar() {
    auto* tb = addToolBar("Main Toolbar");
    tb->setMovable(false);
    tb->setIconSize(QSize(16, 16));
    tb->setToolButtonStyle(Qt::ToolButtonIconOnly);

    // File buttons
    auto* actNew = tb->addAction(QIcon(":/icons/document-24.png"), "New NBT File (Ctrl+N)", this, &MainWindow::onNewFile);
    actNew->setToolTip("New NBT File (Ctrl+N)");
    auto* actOpen = tb->addAction(QIcon(":/icons/folder-open-document.png"), "Open File (Ctrl+O)", this, &MainWindow::onOpenFile);
    actOpen->setToolTip("Open File (Ctrl+O)");
    auto* actFolder = tb->addAction(QIcon(":/icons/folder-open.png"), "Open Folder (Ctrl+Shift+O)", this, &MainWindow::onOpenFolder);
    actFolder->setToolTip("Open Folder (Ctrl+Shift+O)");
    tb->addAction(m_actSaveAll);
    tb->addAction(m_actRefresh);

    tb->addSeparator();
    tb->addAction(m_actCut);
    tb->addAction(m_actCopy);
    tb->addAction(m_actPaste);

    tb->addSeparator();
    tb->addAction(m_actRename);
    tb->addAction(m_actEditValue);
    tb->addAction(m_actDelete);

    tb->addSeparator();

    // 12 standard Tag creation buttons (matching exact Redstone NBT toolbar order)
    struct TagBtnDef {
        uint8_t type;
        const char* icon;
        const char* tip;
    };
    const TagBtnDef tagBtns[] = {
        {1,  ":/icons/document-attribute-b.png", "Add Byte Tag"},
        {2,  ":/icons/document-attribute-s.png", "Add Short Tag"},
        {3,  ":/icons/document-attribute-i.png", "Add Int Tag"},
        {4,  ":/icons/document-attribute-l.png", "Add Long Tag"},
        {5,  ":/icons/document-attribute-f.png", "Add Float Tag"},
        {6,  ":/icons/document-attribute-d.png", "Add Double Tag"},
        {7,  ":/icons/edit-code-b.png",          "Add Byte Array Tag"},
        {11, ":/icons/edit-code-i.png",          "Add Int Array Tag"},
        {12, ":/icons/edit-code-l.png",          "Add Long Array Tag"},
        {8,  ":/icons/edit-small-caps.png",      "Add String Tag"},
        {9,  ":/icons/edit-list.png",            "Add List Tag"},
        {10, ":/icons/folder-open.png",          "Add Compound Tag"},
    };
    for (const auto& def : tagBtns) {
        auto* act = tb->addAction(QIcon(def.icon), def.tip);
        act->setToolTip(def.tip);
        connect(act, &QAction::triggered, this, [this, t = def.type]() { onAddTag(t); });
        m_addTagActions[def.type] = act;
    }

    // Expanding spacer so compact Search sits on the right
    auto* spacer = new QWidget(tb);
    spacer->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Preferred);
    tb->addWidget(spacer);

    auto* searchWrap = new QWidget(tb);
    auto* searchLayout = new QHBoxLayout(searchWrap);
    searchLayout->setContentsMargins(6, 0, 4, 0);
    searchLayout->setSpacing(4);

    auto* bino = new QLabel(searchWrap);
    bino->setPixmap(QPixmap(":/icons/binocular.png").scaled(16, 16, Qt::KeepAspectRatio, Qt::SmoothTransformation));
    searchLayout->addWidget(bino);

    m_searchEdit = new QLineEdit(searchWrap);
    m_searchEdit->setPlaceholderText("Search");
    m_searchEdit->setFixedWidth(190);
    m_searchEdit->setFixedHeight(26);
    connect(m_searchEdit, &QLineEdit::returnPressed, this, &MainWindow::onRunSearch);
    searchLayout->addWidget(m_searchEdit);

    auto* nextBtn = new QPushButton(searchWrap);
    nextBtn->setIcon(QIcon(":/icons/binocular--arrow.png"));
    nextBtn->setIconSize(QSize(16, 16));
    nextBtn->setFixedSize(26, 26);
    nextBtn->setToolTip("Find Next (F3)");
    nextBtn->setFlat(true);
    connect(nextBtn, &QPushButton::clicked, this, &MainWindow::onFindNext);
    searchLayout->addWidget(nextBtn);

    m_searchSpinner = new QProgressBar(searchWrap);
    m_searchSpinner->setRange(0, 0);
    m_searchSpinner->setFixedSize(36, 10);
    m_searchSpinner->hide();
    searchLayout->addWidget(m_searchSpinner);

    tb->addWidget(searchWrap);
}

void MainWindow::setupCentralWorkspace() {
    m_splitter = new QSplitter(Qt::Horizontal, this);
    m_splitter->setHandleWidth(4);

    // Left stack: Empty drop zone card OR TreeView
    m_leftStack = new QStackedWidget(m_splitter);

    // Page 0: Empty Drop Zone
    m_emptyDropWidget = new QWidget(m_leftStack);
    auto* emptyOuter = new QVBoxLayout(m_emptyDropWidget);
    emptyOuter->setAlignment(Qt::AlignCenter);

    auto* card = new QFrame(m_emptyDropWidget);
    card->setObjectName("DropCard");
    card->setMaximumWidth(520);
    auto* cardLayout = new QVBoxLayout(card);
    cardLayout->setSpacing(10);
    cardLayout->setContentsMargins(32, 24, 32, 24);
    cardLayout->setAlignment(Qt::AlignCenter);

    auto* logo = new QLabel(card);
    logo->setPixmap(QPixmap(":/icons/redstone-nbt-256.png").scaled(52, 52, Qt::KeepAspectRatio, Qt::SmoothTransformation));
    logo->setAlignment(Qt::AlignCenter);
    cardLayout->addWidget(logo);

    auto* h1 = new QLabel("Drop files or folders here", card);
    h1->setStyleSheet("font-size: 15px; font-weight: bold; color: #ECEFF4;");
    h1->setAlignment(Qt::AlignCenter);
    cardLayout->addWidget(h1);

    auto* h3 = new QLabel("Or use File → Open (Ctrl+O) / New (Ctrl+N)", card);
    h3->setStyleSheet("font-size: 12px; color: #8892B0; margin-top: 2px;");
    h3->setAlignment(Qt::AlignCenter);
    cardLayout->addWidget(h3);

    emptyOuter->addWidget(card);
    m_leftStack->addWidget(m_emptyDropWidget);

    // Page 1: TreeView
    m_treeView = new QTreeView(m_leftStack);
    m_treeView->setModel(m_model);
    m_treeView->setItemDelegate(m_delegate);
    m_treeView->setHeaderHidden(true);
    m_treeView->setUniformRowHeights(true);
    m_treeView->setAnimated(false);
    m_treeView->setIndentation(20);
    m_treeView->setExpandsOnDoubleClick(false); // We handle double-click ourselves!
    m_treeView->setEditTriggers(QAbstractItemView::EditKeyPressed);
    m_treeView->setContextMenuPolicy(Qt::CustomContextMenu);
    m_treeView->viewport()->setMouseTracking(true);
    m_treeView->installEventFilter(this);

    connect(m_treeView->selectionModel(), &QItemSelectionModel::selectionChanged,
            this, &MainWindow::onSelectionChanged);
    connect(m_treeView, &QTreeView::clicked, this, &MainWindow::onTreeClicked);
    connect(m_treeView, &QTreeView::doubleClicked, this, &MainWindow::onTreeDoubleClicked);
    connect(m_treeView, &QTreeView::customContextMenuRequested, this, &MainWindow::onTreeContextMenu);
    connect(m_treeView, &QTreeView::collapsed, this, &MainWindow::onTreeCollapsed);

    m_leftStack->addWidget(m_treeView);
    m_splitter->addWidget(m_leftStack);

    // Right panel: On-demand Search Results
    m_searchPanel = new QWidget(m_splitter);
    m_searchPanel->setObjectName("SearchPanel");
    m_searchPanel->setMinimumWidth(240);
    m_searchPanel->hide();

    auto* spLayout = new QVBoxLayout(m_searchPanel);
    spLayout->setContentsMargins(8, 6, 8, 8);
    spLayout->setSpacing(6);

    auto* headerRow = new QHBoxLayout();
    m_searchHeader = new QLabel("Search Results", m_searchPanel);
    m_searchHeader->setStyleSheet("font-weight: bold; color: #D8DEE9;");
    headerRow->addWidget(m_searchHeader, 1);

    auto* closeSearchBtn = new QPushButton("✕", m_searchPanel);
    closeSearchBtn->setFixedSize(22, 22);
    closeSearchBtn->setFlat(true);
    closeSearchBtn->setToolTip("Close Search Results");
    connect(closeSearchBtn, &QPushButton::clicked, this, &MainWindow::onCloseSearchResults);
    headerRow->addWidget(closeSearchBtn);
    spLayout->addLayout(headerRow);

    m_searchList = new QListWidget(m_searchPanel);
    m_searchList->setWordWrap(true);
    connect(m_searchList, &QListWidget::itemClicked, this, &MainWindow::onSearchResultActivated);
    connect(m_searchList, &QListWidget::itemActivated, this, &MainWindow::onSearchResultActivated);
    spLayout->addWidget(m_searchList, 1);

    m_splitter->addWidget(m_searchPanel);
    m_splitter->setStretchFactor(0, 1);
    m_splitter->setStretchFactor(1, 0);

    setCentralWidget(m_splitter);
}

void MainWindow::setupStatusBar() {
    m_statusLabel = new QLabel("Ready", this);
    m_statusLabel->setStyleSheet("color: #8B949E;");
    statusBar()->addWidget(m_statusLabel, 1);

    m_formatLabel = new QLabel("", this);
    m_formatLabel->setStyleSheet("color: #6B7280; padding-right: 6px;");
    statusBar()->addPermanentWidget(m_formatLabel);
}

void MainWindow::applyDarkTheme() {
    setStyleSheet(
        "QMainWindow, QDialog { background-color: #1E1F22; color: #E1E4EA; }"
        "QMenuBar { background-color: #26282D; color: #E1E4EA; border-bottom: 1px solid #33373E; }"
        "QMenuBar::item:selected { background-color: #33373E; }"
        "QMenu { background-color: #26282D; color: #E1E4EA; border: 1px solid #383C44; }"
        "QMenu::item:selected { background-color: #264468; }"
        "QMenu::item:disabled { color: #5B626E; }"
        "QToolBar { background-color: #26282D; border: none; border-bottom: 1px solid #33373E; padding: 3px 6px; spacing: 2px; }"
        "QToolButton { background: transparent; border: none; border-radius: 3px; padding: 4px; }"
        "QToolButton:hover { background-color: #33373E; }"
        "QToolButton:pressed { background-color: #25282D; }"
        "QTreeView { background-color: #1A1B1E; border: none; color: #E1E4EA; outline: none; }"
        "QListWidget { background-color: transparent; border: none; color: #D8DEE9; outline: none; }"
        "QListWidget::item { padding: 5px 6px; border-bottom: 1px solid #2D3139; }"
        "QListWidget::item:selected { background-color: #264468; color: #FFFFFF; }"
        "QLineEdit, QPlainTextEdit, QComboBox { background-color: #1B1C1E; color: #ECEFF4; border: 1px solid #383C44; border-radius: 3px; padding: 3px 6px; }"
        "QLineEdit:focus, QPlainTextEdit:focus, QComboBox:focus { border-color: #388BFD; }"
        "QPushButton { background-color: #2D3139; color: #E1E4EA; border: 1px solid #3E4451; border-radius: 4px; padding: 5px 12px; }"
        "QPushButton:hover { background-color: #383E4A; }"
        "QPushButton:disabled { color: #5B626E; background-color: #23252A; }"
        "QStatusBar { background-color: #26282D; border-top: 1px solid #33373E; }"
        "QSplitter::handle { background-color: #26282D; }"
        "#DropCard { background-color: #212328; border: 1px solid #363A42; border-radius: 10px; }"
        "#SearchPanel { background-color: #212327; border-left: 1px solid #33373E; }"
    );
}

void MainWindow::openPathFromCli(const QString& rawPath) {
    QByteArray utf8 = rawPath.toUtf8();
    rust::String norm = redstone::ffi::normalize_cli_path(toRustStr(utf8));
    QString clean = toQStr(norm);
    if (clean.isEmpty()) return;

    QByteArray cleanUtf8 = clean.toUtf8();
    try {
        uint64_t rootId = m_ws->open_path(toRustStr(cleanUtf8));
        m_model->notifyFullReset();
        updateEmptyState();
        selectAndRevealNode(rootId);
        if (auto idx = m_model->indexForNodeId(rootId); idx.isValid()) {
            m_treeView->expand(idx);
        }
        setStatus(QString("Opened: %1").arg(QFileInfo(clean).fileName()));
        updateToolStates();
    } catch (const std::exception& e) {
        setStatus(QString("Failed to open '%1': %2").arg(clean, QString::fromUtf8(e.what())));
    }
}

void MainWindow::dragEnterEvent(QDragEnterEvent* event) {
    if (event->mimeData()->hasUrls()) {
        event->acceptProposedAction();
    }
}

void MainWindow::dropEvent(QDropEvent* event) {
    const auto urls = event->mimeData()->urls();
    int opened = 0;
    QString lastName;
    uint64_t lastRoot = 0;

    for (const QUrl& url : urls) {
        if (!url.isLocalFile()) continue;
        QString localPath = url.toLocalFile();
        QByteArray utf8 = localPath.toUtf8();
        try {
            lastRoot = m_ws->open_path(toRustStr(utf8));
            lastName = QFileInfo(localPath).fileName();
            ++opened;
        } catch (const std::exception& e) {
            setStatus(QString("Could not open '%1': %2").arg(QFileInfo(localPath).fileName(), QString::fromUtf8(e.what())));
        }
    }

    if (opened > 0) {
        m_model->notifyFullReset();
        updateEmptyState();
        if (lastRoot != 0) {
            selectAndRevealNode(lastRoot);
            if (auto idx = m_model->indexForNodeId(lastRoot); idx.isValid()) {
                m_treeView->expand(idx);
            }
        }
        setStatus(opened == 1
                      ? QString("Opened: %1").arg(lastName)
                      : QString("Opened %1 items from drag & drop.").arg(opened));
        updateToolStates();
        event->acceptProposedAction();
    }
}

void MainWindow::closeEvent(QCloseEvent* event) {
    if (m_ws->has_unsaved_changes()) {
        auto choice = QMessageBox::warning(
            this,
            "Unsaved Changes",
            "You have unsaved changes in one or more open NBT files or chunks.\nDo you want to save before exiting?",
            QMessageBox::Save | QMessageBox::Discard | QMessageBox::Cancel,
            QMessageBox::Save);

        if (choice == QMessageBox::Cancel) {
            event->ignore();
            return;
        }
        if (choice == QMessageBox::Save) {
            onSaveAll();
            if (m_ws->has_unsaved_changes()) {
                event->ignore();
                return;
            }
        }
    }
    event->accept();
}

bool MainWindow::eventFilter(QObject* watched, QEvent* event) {
    if (watched == m_treeView && event->type() == QEvent::KeyPress) {
        auto* ke = static_cast<QKeyEvent*>(event);
        if ((ke->key() == Qt::Key_Return || ke->key() == Qt::Key_Enter) &&
            QApplication::focusWidget() == m_treeView) {
            onEditValue();
            return true;
        }
    }
    return QMainWindow::eventFilter(watched, event);
}

uint64_t MainWindow::selectedNodeId() const {
    if (!m_treeView || !m_treeView->selectionModel()) return 0;
    QModelIndex idx = m_treeView->currentIndex();
    return m_model->nodeIdFromIndex(idx);
}

void MainWindow::selectAndRevealNode(uint64_t nodeId) {
    if (nodeId == 0) return;

    // Build ancestor chain from root down to nodeId
    std::vector<uint64_t> chain;
    uint64_t cur = nodeId;
    while (cur != 0) {
        chain.push_back(cur);
        cur = m_ws->parent(cur);
    }
    std::reverse(chain.begin(), chain.end());

    // Expand every ancestor so Qt builds model indexes down to nodeId
    for (size_t i = 0; i + 1 < chain.size(); ++i) {
        QModelIndex idx = m_model->indexForNodeId(chain[i]);
        if (idx.isValid()) {
            m_treeView->expand(idx);
        }
    }

    QModelIndex target = m_model->indexForNodeId(nodeId);
    if (target.isValid()) {
        m_treeView->setCurrentIndex(target);
        m_treeView->scrollTo(target, QAbstractItemView::PositionAtCenter);
    }
}

void MainWindow::updateEmptyState() {
    bool hasRoots = !m_ws->roots().empty();
    m_leftStack->setCurrentIndex(hasRoots ? 1 : 0);
}

void MainWindow::updateToolStates() {
    syncFromOsClipboard();
    uint64_t sel = selectedNodeId();
    auto caps = m_ws->capabilities(sel);

    m_actSaveAll->setEnabled(m_ws->has_unsaved_changes());
    m_actSaveAs->setEnabled(caps.can_refresh);
    m_actRefresh->setEnabled(caps.can_refresh);
    m_actCloseRoot->setEnabled(sel != 0 && m_ws->parent(sel) == 0);

    m_actCut->setEnabled(caps.can_cut);
    m_actCopy->setEnabled(caps.can_copy);
    m_actPaste->setEnabled(caps.can_paste);
    m_actRename->setEnabled(caps.can_rename);
    m_actEditValue->setEnabled(caps.can_edit_value);
    m_actDelete->setEnabled(caps.can_delete);
    m_actMoveUp->setEnabled(caps.can_move_up);
    m_actMoveDown->setEnabled(caps.can_move_down);

    for (uint8_t t = 1; t <= 12; ++t) {
        if (m_addTagActions[t]) {
            bool enabled = (caps.can_add_mask & (1u << t)) != 0;
            m_addTagActions[t]->setEnabled(enabled);
        }
    }

    if (sel != 0) {
        QString fmt = toQStr(m_ws->node_format_summary(sel));
        m_formatLabel->setText(fmt.isEmpty() ? "" : fmt);
    } else {
        m_formatLabel->setText("");
    }
}

void MainWindow::setStatus(const QString& msg) {
    m_statusLabel->setText(msg);
}

void MainWindow::syncFromOsClipboard() {
    if (auto* cb = QApplication::clipboard()) {
        if (const QMimeData* mime = cb->mimeData()) {
            if (mime->hasFormat(kClipboardMimeType)) {
                QByteArray data = mime->data(kClipboardMimeType);
                if (!data.isEmpty()) {
                    try {
                        rust::Slice<const uint8_t> slice(
                            reinterpret_cast<const uint8_t*>(data.constData()),
                            static_cast<size_t>(data.size()));
                        m_ws->set_clipboard_bytes(slice);
                    } catch (...) {
                    }
                }
            }
        }
    }
}

void MainWindow::writeToOsClipboard(const rust::Vec<uint8_t>& bytes) {
    if (auto* cb = QApplication::clipboard()) {
        auto* mime = new QMimeData();
        mime->setData(
            kClipboardMimeType,
            QByteArray(reinterpret_cast<const char*>(bytes.data()), static_cast<qsizetype>(bytes.size())));
        cb->setMimeData(mime);
    }
}

// ---- File Operations ----

void MainWindow::onNewFile() {
    QString selectedFilter;
    QString path = QFileDialog::getSaveFileName(
        this,
        "Create New NBT File",
        "new.nbt",
        "Uncompressed NBT File (*.nbt);;GZip-compressed NBT File (*.dat *.nbt);;Zlib-compressed NBT File (*.nbt *.dat);;All Files (*)",
        &selectedFilter);
    if (path.isEmpty()) return;

    uint8_t compId = 0; // None
    if (selectedFilter.startsWith("GZip") || path.endsWith(".dat", Qt::CaseInsensitive)) {
        compId = 1; // GZip
    } else if (selectedFilter.startsWith("Zlib")) {
        compId = 2; // Zlib
    }

    QByteArray utf8 = path.toUtf8();
    try {
        uint64_t rootId = m_ws->create_new_nbt_file(toRustStr(utf8), compId, rust::Str("", 0));
        m_model->notifyFullReset();
        updateEmptyState();
        selectAndRevealNode(rootId);
        setStatus(QString("Created new NBT file: %1").arg(QFileInfo(path).fileName()));
        updateToolStates();
    } catch (const std::exception& e) {
        setStatus(QString("Error creating file: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onOpenFile() {
    QString path = QFileDialog::getOpenFileName(
        this,
        "Open Minecraft NBT or Region File",
        QString(),
        "All Supported Files (*.dat *.nbt *.mca *.mcr *.schematic *.schem *.litematic *.mcstructure *.dat_mcr *.dat_old *.bpt *.rc);;"
        "NBT Data Files (*.dat *.nbt *.dat_old);;"
        "Minecraft Region Files (*.mca *.mcr);;"
        "Schematic Files (*.schematic *.schem *.litematic);;"
        "Bedrock Structures (*.mcstructure);;"
        "All Files (*)");
    if (path.isEmpty()) return;
    openPathFromCli(path);
}

void MainWindow::onOpenFolder() {
    QString dir = QFileDialog::getExistingDirectory(this, "Open Directory / World Folder");
    if (dir.isEmpty()) return;
    openPathFromCli(dir);
}

void MainWindow::onOpenMinecraftSaves() {
    QString defaultDir = toQStr(redstone::ffi::default_minecraft_saves_dir());
    if (!defaultDir.isEmpty() && QDir(defaultDir).exists()) {
        openPathFromCli(defaultDir);
    } else {
        onOpenFolder();
    }
}

void MainWindow::onCloseRoot() {
    uint64_t sel = selectedNodeId();
    if (sel == 0 || m_ws->parent(sel) != 0) return;

    try {
        auto view = m_ws->node_view(sel);
        if (view.is_modified) {
            auto res = QMessageBox::warning(
                this, "Unsaved Changes",
                QString("'%1' has unsaved changes. Close without saving?").arg(toQStr(view.full_display)),
                QMessageBox::Yes | QMessageBox::No, QMessageBox::No);
            if (res != QMessageBox::Yes) return;
        }
        m_ws->close_root(sel);
        m_model->notifyFullReset();
        updateEmptyState();
        updateToolStates();
        setStatus("Closed root.");
    } catch (const std::exception& e) {
        setStatus(QString("Error: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onSaveAll() {
    try {
        size_t saved = m_ws->save_all();
        m_model->notifySubtreeChanged(0);
        updateToolStates();
        setStatus(saved > 0
                      ? QString("Successfully saved %1 modified file(s)/chunk(s).").arg(saved)
                      : "No modifications to save.");
    } catch (const std::exception& e) {
        QMessageBox::critical(this, "Save Failed", QString::fromUtf8(e.what()));
        setStatus(QString("Save failed: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onSaveAs() {
    uint64_t target = selectedNodeId();
    if (target == 0) {
        auto roots = m_ws->roots();
        if (!roots.empty()) target = roots[0];
    }
    if (target == 0) return;

    QString selectedFilter;
    QString path = QFileDialog::getSaveFileName(
        this,
        "Save NBT File As",
        "export.nbt",
        "GZip-compressed NBT File (*.dat *.nbt);;Uncompressed NBT File (*.nbt);;Zlib-compressed NBT File (*.nbt *.dat);;All Files (*)",
        &selectedFilter);
    if (path.isEmpty()) return;

    uint8_t compId = 1; // GZip
    if (selectedFilter.startsWith("Uncompressed")) {
        compId = 0;
    } else if (selectedFilter.startsWith("Zlib")) {
        compId = 2;
    }

    QByteArray utf8 = path.toUtf8();
    try {
        uint64_t fileId = m_ws->save_as(target, toRustStr(utf8), compId);
        m_model->notifyNodeChanged(fileId);
        updateToolStates();
        setStatus(QString("Saved file as: %1").arg(QFileInfo(path).fileName()));
    } catch (const std::exception& e) {
        setStatus(QString("Save As failed: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onRefresh() {
    uint64_t sel = selectedNodeId();
    try {
        if (sel != 0) {
            uint64_t refreshed = m_ws->refresh_node(sel);
            m_model->notifyFullReset();
            selectAndRevealNode(refreshed);
            setStatus("Refreshed from disk.");
        } else {
            auto roots = m_ws->roots();
            for (uint64_t r : roots) {
                m_ws->refresh_node(r);
            }
            m_model->notifyFullReset();
            setStatus("Refreshed all open roots.");
        }
        updateToolStates();
    } catch (const std::exception& e) {
        setStatus(QString("Refresh error: %1").arg(QString::fromUtf8(e.what())));
    }
}

// ---- Edit Operations ----

void MainWindow::onCut() {
    uint64_t sel = selectedNodeId();
    if (sel == 0) return;
    try {
        uint64_t parentId = m_ws->parent(sel);
        auto bytes = m_ws->cut_node(sel);
        writeToOsClipboard(bytes);
        m_model->notifySubtreeChanged(parentId);
        m_model->notifyNodeChanged(parentId);
        updateToolStates();
        setStatus("Cut tag to clipboard.");
    } catch (const std::exception& e) {
        setStatus(QString("Cut failed: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onCopy() {
    uint64_t sel = selectedNodeId();
    if (sel == 0) return;
    try {
        auto bytes = m_ws->copy_node(sel);
        writeToOsClipboard(bytes);
        updateToolStates();
        setStatus("Copied tag to clipboard.");
    } catch (const std::exception& e) {
        setStatus(QString("Copy failed: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onPaste() {
    syncFromOsClipboard();
    uint64_t sel = selectedNodeId();
    try {
        uint64_t newId = m_ws->paste_into(sel);
        m_model->notifySubtreeChanged(m_ws->parent(newId));
        m_model->notifyNodeChanged(m_ws->parent(newId));
        selectAndRevealNode(newId);
        updateToolStates();
        setStatus("Pasted tag from clipboard.");
    } catch (const std::exception& e) {
        setStatus(QString("Paste failed: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onRename() {
    uint64_t sel = selectedNodeId();
    if (sel == 0) return;
    try {
        auto view = m_ws->node_view(sel);
        bool isFileRoot = (view.kind == 1);
        uint64_t parentId = m_ws->parent(sel);
        QString curName = toQStr(m_ws->node_tag_name(sel));

        RenameTagDialog dlg(*m_ws, parentId, curName, isFileRoot, this);
        if (dlg.exec() == QDialog::Accepted) {
            QByteArray utf8 = dlg.resultName().toUtf8();
            m_ws->rename_node(sel, toRustStr(utf8));
            m_model->notifySubtreeChanged(parentId);
            m_model->notifyNodeChanged(sel);
            selectAndRevealNode(sel);
            updateToolStates();
            setStatus(QString("Renamed to '%1'.").arg(dlg.resultName()));
        }
    } catch (const std::exception& e) {
        setStatus(QString("Rename failed: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onEditValue() {
    QModelIndex idx = m_treeView->currentIndex();
    uint64_t sel = m_model->nodeIdFromIndex(idx);
    if (sel == 0) return;

    try {
        auto view = m_ws->node_view(sel);
        if (view.is_scalar) {
            m_treeView->edit(idx);
            return;
        }
        if (view.is_container) {
            if (m_treeView->isExpanded(idx)) {
                m_treeView->collapse(idx);
            } else {
                m_treeView->expand(idx);
            }
            return;
        }
        if (view.is_array) {
            QString dataStr = toQStr(m_ws->array_edit_string(sel));
            QString tagName = toQStr(m_ws->node_tag_name(sel));
            QString subtitle;
            switch (view.kind) {
                case 17: subtitle = "Byte Array — enter values from -128 to 255 or 0x00 hex, separated by commas/spaces."; break;
                case 21: subtitle = "Int Array — enter 32-bit integers separated by commas/spaces."; break;
                case 22: subtitle = "Long Array — enter 64-bit integers separated by commas/spaces."; break;
                case 23: subtitle = "Short Array — enter 16-bit integers separated by commas/spaces."; break;
                default: subtitle = "Array data"; break;
            }
            EditArrayDialog dlg(QString("Edit Array: %1").arg(tagName.isEmpty() ? "data" : tagName),
                                subtitle, dataStr, this);
            if (dlg.exec() == QDialog::Accepted) {
                QByteArray utf8 = dlg.resultData().toUtf8();
                bool changed = m_ws->edit_array(sel, toRustStr(utf8));
                if (changed) {
                    m_model->notifyNodeChanged(sel);
                    updateToolStates();
                    setStatus(QString("Updated array: %1").arg(tagName.isEmpty() ? "data" : tagName));
                }
            }
        }
    } catch (const std::exception& e) {
        setStatus(QString("Edit error: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onDelete() {
    uint64_t sel = selectedNodeId();
    if (sel == 0) return;
    try {
        uint64_t parentId = m_ws->parent(sel);
        QString label = toQStr(m_ws->node_view(sel).full_display);
        m_ws->delete_node(sel);
        m_model->notifySubtreeChanged(parentId);
        m_model->notifyNodeChanged(parentId);
        updateToolStates();
        setStatus(QString("Deleted: %1").arg(label));
    } catch (const std::exception& e) {
        setStatus(QString("Delete failed: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onMoveUp() {
    uint64_t sel = selectedNodeId();
    if (sel == 0) return;
    try {
        uint64_t parentId = m_ws->parent(sel);
        m_ws->move_list_item(sel, -1);
        m_model->notifySubtreeChanged(parentId);
        selectAndRevealNode(sel);
        updateToolStates();
        setStatus("Moved tag up.");
    } catch (const std::exception& e) {
        setStatus(QString("Move failed: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onMoveDown() {
    uint64_t sel = selectedNodeId();
    if (sel == 0) return;
    try {
        uint64_t parentId = m_ws->parent(sel);
        m_ws->move_list_item(sel, 1);
        m_model->notifySubtreeChanged(parentId);
        selectAndRevealNode(sel);
        updateToolStates();
        setStatus("Moved tag down.");
    } catch (const std::exception& e) {
        setStatus(QString("Move failed: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onAddTag(uint8_t tagType) {
    uint64_t sel = selectedNodeId();
    uint64_t target = m_ws->target_container_for_new_tag(sel, tagType);
    if (target == 0) {
        setStatus("Select a compatible Compound, List, File, or Chunk container first.");
        return;
    }

    bool hasName = m_ws->container_requires_name(target);
    CreateTagDialog dlg(*m_ws, target, tagType, hasName, this);
    if (dlg.exec() == QDialog::Accepted) {
        QByteArray nameUtf8 = dlg.resultName().toUtf8();
        QByteArray valUtf8 = dlg.resultValue().toUtf8();
        try {
            uint64_t newId = m_ws->create_tag_from_inputs(
                target,
                tagType,
                toRustStr(nameUtf8),
                hasName,
                toRustStr(valUtf8),
                dlg.resultListElementType());
            m_model->notifySubtreeChanged(target);
            m_model->notifyNodeChanged(target);
            selectAndRevealNode(newId);
            updateToolStates();
            setStatus(QString("Added new tag%1.").arg(hasName ? QString(": %1").arg(dlg.resultName()) : ""));
        } catch (const std::exception& e) {
            setStatus(QString("Add tag failed: %1").arg(QString::fromUtf8(e.what())));
        }
    }
}

// ---- Search ----

void MainWindow::onFocusSearch() {
    m_searchEdit->setFocus();
    m_searchEdit->selectAll();
}

void MainWindow::onRunSearch() {
    QString query = m_searchEdit->text().trimmed();
    if (query.isEmpty()) return;

    m_searchSpinner->show();
    QApplication::processEvents();

    QByteArray utf8 = query.toUtf8();
    auto hits = m_ws->search(toRustStr(utf8), 2000);

    m_searchSpinner->hide();
    m_searchList->clear();
    m_searchCursor = -1;

    for (const auto& h : hits) {
        auto* item = new QListWidgetItem(
            QString("%1\n%2").arg(toQStr(h.match_text), toQStr(h.display_path)),
            m_searchList);
        item->setData(Qt::UserRole, QVariant::fromValue<qulonglong>(h.index));
    }

    m_searchHeader->setText(QString("Search Results (%1)").arg(hits.size()));
    m_searchPanel->setVisible(!hits.empty());
    if (!hits.empty()) {
        m_splitter->setSizes({std::max(500, width() - 320), 320});
        onFindNext();
    }
    setStatus(QString("Search complete: Found %1 match(es).").arg(hits.size()));
}

void MainWindow::onFindNext() {
    int count = m_searchList->count();
    if (count == 0) {
        if (!m_searchEdit->text().trimmed().isEmpty()) {
            onRunSearch();
        } else {
            setStatus("No search results.");
        }
        return;
    }

    m_searchCursor = (m_searchCursor + 1) % count;
    auto* item = m_searchList->item(m_searchCursor);
    m_searchList->setCurrentItem(item);
    onSearchResultActivated(item);
}

void MainWindow::onSearchResultActivated(QListWidgetItem* item) {
    if (!item) return;
    size_t idx = static_cast<size_t>(item->data(Qt::UserRole).toULongLong());
    try {
        uint64_t nodeId = m_ws->navigate_search_hit(idx);
        m_model->notifySubtreeChanged(0);
        selectAndRevealNode(nodeId);
        updateToolStates();
        setStatus(QString("Jumped to: %1").arg(toQStr(m_ws->node_view(nodeId).full_display)));
    } catch (const std::exception& e) {
        setStatus(QString("Navigation error: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onCloseSearchResults() {
    m_searchPanel->hide();
}

// ---- View ----

void MainWindow::onSetSortMode(uint8_t mode) {
    m_ws->set_sort_mode(mode);
    m_model->notifySubtreeChanged(0);
    const char* names[] = {"ContainersFirst", "Alphabetical", "TagType", "FileOrder"};
    setStatus(QString("Sort order: %1").arg(mode < 4 ? names[mode] : "Default"));
}

void MainWindow::onExpandAll() {
    uint64_t sel = selectedNodeId();
    try {
        m_ws->expand_all(sel, 5);
        m_model->notifySubtreeChanged(sel);
        if (sel != 0) {
            if (auto idx = m_model->indexForNodeId(sel); idx.isValid()) {
                m_treeView->expandRecursively(idx, 5);
            }
        } else {
            m_treeView->expandToDepth(5);
        }
    } catch (const std::exception& e) {
        setStatus(QString("Expand error: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onCollapseAll() {
    uint64_t sel = selectedNodeId();
    try {
        if (sel != 0) {
            if (auto idx = m_model->indexForNodeId(sel); idx.isValid()) {
                m_treeView->collapse(idx);
            }
        } else {
            m_treeView->collapseAll();
        }
        m_ws->collapse_all(sel);
        m_model->notifySubtreeChanged(sel);
    } catch (const std::exception& e) {
        setStatus(QString("Collapse error: %1").arg(QString::fromUtf8(e.what())));
    }
}

void MainWindow::onAbout() {
    AboutDialog dlg(this);
    dlg.exec();
}

// ---- Tree Interactions ----

void MainWindow::onSelectionChanged() {
    updateToolStates();
}

void MainWindow::onTreeClicked(const QModelIndex& index) {
    if (!index.isValid()) return;
    if (!index.data(NbtTreeModel::IsScalarRole).toBool()) return;

    // Single-click directly on the value portion begins inline edit immediately (matching .NET!)
    QPoint viewportPos = m_treeView->viewport()->mapFromGlobal(QCursor::pos());
    QRect itemRect = m_treeView->visualRect(index);
    QStyleOptionViewItem opt;
    opt.rect = itemRect;
    int valX = m_delegate->valueXOffset(opt, index);
    if (viewportPos.x() >= valX - 2) {
        m_treeView->edit(index);
    }
}

void MainWindow::onTreeDoubleClicked(const QModelIndex& index) {
    if (!index.isValid()) return;
    m_treeView->setCurrentIndex(index);
    onEditValue();
}

void MainWindow::onTreeCollapsed(const QModelIndex& index) {
    uint64_t id = m_model->nodeIdFromIndex(index);
    if (id != 0) {
        try {
            m_ws->collapse_node(id);
        } catch (...) {
        }
    }
}

void MainWindow::onTreeContextMenu(const QPoint& pos) {
    QModelIndex idx = m_treeView->indexAt(pos);
    if (idx.isValid()) {
        m_treeView->setCurrentIndex(idx);
    }
    updateToolStates();

    QMenu menu(this);
    menu.addAction(m_actEditValue);
    menu.addAction(m_actRename);
    menu.addAction(m_actDelete);
    menu.addSeparator();
    menu.addAction(m_actCut);
    menu.addAction(m_actCopy);
    menu.addAction(m_actPaste);
    menu.addSeparator();
    menu.addAction(m_actMoveUp);
    menu.addAction(m_actMoveDown);
    menu.addSeparator();

    auto* addSub = menu.addMenu("Add Tag");
    const uint8_t order[] = {1, 2, 3, 4, 5, 6, 7, 11, 12, 8, 9, 10};
    for (uint8_t t : order) {
        if (m_addTagActions[t]) {
            addSub->addAction(m_addTagActions[t]);
        }
    }

    if (m_actCloseRoot->isEnabled()) {
        menu.addSeparator();
        menu.addAction(m_actCloseRoot);
    }

    menu.exec(m_treeView->viewport()->mapToGlobal(pos));
}
