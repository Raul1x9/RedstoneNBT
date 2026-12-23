#include "pch.h"
#include "MainWindow.xaml.h"
#if __has_include("MainWindow.g.cpp")
#include "MainWindow.g.cpp"
#endif

using namespace winrt;
using namespace Microsoft::UI::Xaml;
using namespace Microsoft::UI::Xaml::Controls;
using namespace Microsoft::UI::Xaml::Input;
using namespace Microsoft::UI::Xaml::Media;
using namespace Microsoft::UI::Xaml::Media::Imaging;
using namespace Windows::ApplicationModel::DataTransfer;
using namespace Windows::Storage;
using namespace Windows::Storage::Pickers;
using namespace Windows::Storage::Streams;

namespace winrt::RedstoneNBT::implementation {

static constexpr wchar_t const* kClipboardFormat = L"RedstoneNBT.Tag";

static winrt::hstring tagTypeDisplayName(uint8_t t) {
    switch (t) {
        case 1:  return L"TAG_BYTE";
        case 2:  return L"TAG_SHORT";
        case 3:  return L"TAG_INT";
        case 4:  return L"TAG_LONG";
        case 5:  return L"TAG_FLOAT";
        case 6:  return L"TAG_DOUBLE";
        case 7:  return L"TAG_BYTE_ARRAY";
        case 8:  return L"TAG_STRING";
        case 9:  return L"TAG_LIST";
        case 10: return L"TAG_COMPOUND";
        case 11: return L"TAG_INT_ARRAY";
        case 12: return L"TAG_LONG_ARRAY";
        case 13: return L"TAG_SHORT_ARRAY";
        default: return L"TAG";
    }
}

MainWindow::MainWindow() {
    InitializeComponent();

    wchar_t exePath[MAX_PATH]{};
    GetModuleFileNameW(nullptr, exePath, MAX_PATH);
    m_assetsDir = (std::filesystem::path(exePath).parent_path() / L"Assets").wstring();

    setupWindowChrome();
    buildToolbar();
    EmptyLogoImage().Source(loadIcon(L"redstone-nbt-256.png"));

    updateEmptyState();
    updateToolStates();
}

void MainWindow::setupWindowChrome() {
    Title(L"Redstone NBT");
    Microsoft::UI::Xaml::Window win = *this;
    if (auto nativeWin = win.try_as<::IWindowNative>()) {
        nativeWin->get_WindowHandle(&m_hwnd);
    }

    if (auto appWin = this->AppWindow()) {
        appWin.Resize({ 1100, 700 });
        auto icoPath = (std::filesystem::path(m_assetsDir) / L"redstone-nbt.ico").wstring();
        if (std::filesystem::exists(icoPath)) {
            appWin.SetIcon(hstring{ icoPath });
        }
        appWin.Closing([this](auto const&, Microsoft::UI::Windowing::AppWindowClosingEventArgs const& args) {
            if (!m_forceClosing && m_ws.hasUnsavedChanges()) {
                args.Cancel(true);
                confirmUnsavedCloseAsync();
            }
        });
    }
}

winrt::fire_and_forget MainWindow::confirmUnsavedCloseAsync() {
    ContentDialog dlg;
    dlg.XamlRoot(RootGrid().XamlRoot());
    dlg.Title(box_value(L"Unsaved Changes"));
    dlg.Content(box_value(L"Do you want to save your changes before exiting?"));
    dlg.PrimaryButtonText(L"Save");
    dlg.SecondaryButtonText(L"Don't Save");
    dlg.CloseButtonText(L"Cancel");
    dlg.DefaultButton(ContentDialogButton::Primary);

    auto res = co_await dlg.ShowAsync();
    if (res == ContentDialogResult::Primary) {
        SaveAll_Click(nullptr, nullptr);
        if (!m_ws.hasUnsavedChanges()) {
            m_forceClosing = true;
            Close();
        }
    } else if (res == ContentDialogResult::Secondary) {
        m_forceClosing = true;
        Close();
    }
}

void MainWindow::buildToolbar() {
    auto panel = ToolbarButtonsPanel();

    auto makeBtn = [this](wchar_t const* icon, wchar_t const* tip, auto handler) -> Button {
        Button b;
        b.Width(28);
        b.Height(28);
        b.Padding(Thickness{ 4, 4, 4, 4 });
        b.Background(SolidColorBrush(Microsoft::UI::Colors::Transparent()));
        b.BorderThickness(Thickness{ 0, 0, 0, 0 });
        Image img;
        img.Width(16);
        img.Height(16);
        img.Source(loadIcon(icon));
        b.Content(img);
        ToolTipService::SetToolTip(b, box_value(hstring{ tip }));
        b.Click(handler);
        return b;
    };

    auto addSep = [&panel]() {
        Border sep;
        sep.Width(1);
        sep.Height(18);
        sep.Margin(Thickness{ 4, 2, 4, 2 });
        sep.Background(SolidColorBrush(Windows::UI::Color{ 255, 56, 60, 68 }));
        panel.Children().Append(sep);
    };

    panel.Children().Append(makeBtn(L"document-24.png", L"New NBT File (Ctrl+N)", [this](auto const& s, auto const& e) { NewFile_Click(s, e); }));
    panel.Children().Append(makeBtn(L"folder-open-document.png", L"Open File (Ctrl+O)", [this](auto const& s, auto const& e) { OpenFile_Click(s, e); }));
    panel.Children().Append(makeBtn(L"folder-open.png", L"Open Folder (Ctrl+Shift+O)", [this](auto const& s, auto const& e) { OpenFolder_Click(s, e); }));
    m_btnSave = makeBtn(L"disk.png", L"Save All (Ctrl+S)", [this](auto const& s, auto const& e) { SaveAll_Click(s, e); });
    m_btnRefresh = makeBtn(L"arrow-circle-double-135.png", L"Refresh (F5)", [this](auto const& s, auto const& e) { Refresh_Click(s, e); });
    panel.Children().Append(m_btnSave);
    panel.Children().Append(m_btnRefresh);

    addSep();
    m_btnCut = makeBtn(L"scissors.png", L"Cut (Ctrl+X)", [this](auto const& s, auto const& e) { Cut_Click(s, e); });
    m_btnCopy = makeBtn(L"document-copy.png", L"Copy (Ctrl+C)", [this](auto const& s, auto const& e) { Copy_Click(s, e); });
    m_btnPaste = makeBtn(L"clipboard-paste.png", L"Paste (Ctrl+V)", [this](auto const& s, auto const& e) { Paste_Click(s, e); });
    panel.Children().Append(m_btnCut);
    panel.Children().Append(m_btnCopy);
    panel.Children().Append(m_btnPaste);

    addSep();
    m_btnRename = makeBtn(L"edit-replace.png", L"Rename (Ctrl+R)", [this](auto const& s, auto const& e) { Rename_Click(s, e); });
    m_btnEdit = makeBtn(L"pencil.png", L"Edit Value (Ctrl+E)", [this](auto const& s, auto const& e) { EditValue_Click(s, e); });
    m_btnDelete = makeBtn(L"cross.png", L"Delete (Del)", [this](auto const& s, auto const& e) { Delete_Click(s, e); });
    panel.Children().Append(m_btnRename);
    panel.Children().Append(m_btnEdit);
    panel.Children().Append(m_btnDelete);

    addSep();
    struct TagBtn { uint8_t type; wchar_t const* icon; wchar_t const* tip; };
    const TagBtn defs[] = {
        {1,  L"document-attribute-b.png", L"Add Byte Tag"},
        {2,  L"document-attribute-s.png", L"Add Short Tag"},
        {3,  L"document-attribute-i.png", L"Add Int Tag"},
        {4,  L"document-attribute-l.png", L"Add Long Tag"},
        {5,  L"document-attribute-f.png", L"Add Float Tag"},
        {6,  L"document-attribute-d.png", L"Add Double Tag"},
        {7,  L"edit-code-b.png",          L"Add Byte Array Tag"},
        {11, L"edit-code-i.png",          L"Add Int Array Tag"},
        {12, L"edit-code-l.png",          L"Add Long Array Tag"},
        {8,  L"edit-small-caps.png",      L"Add String Tag"},
        {9,  L"edit-list.png",            L"Add List Tag"},
        {10, L"folder-open.png",          L"Add Compound Tag"},
    };
    for (auto const& d : defs) {
        auto b = makeBtn(d.icon, d.tip, [this, t = d.type](auto const&, auto const&) { addTagAsync(t); });
        m_tagButtons[d.type] = b;
        panel.Children().Append(b);
    }
}

BitmapImage MainWindow::loadIcon(wchar_t const* filename) {
    BitmapImage img;
    try {
        auto full = (std::filesystem::path(m_assetsDir) / filename).generic_wstring();
        std::wstring encoded;
        encoded.reserve(full.size() + 16);
        for (wchar_t ch : full) {
            if (ch == L' ') encoded += L"%20";
            else if (ch == L'#') encoded += L"%23";
            else encoded.push_back(ch);
        }
        img.UriSource(Windows::Foundation::Uri(L"file:///" + encoded));
    } catch (...) {
    }
    return img;
}

wchar_t const* MainWindow::iconFileForKind(uint8_t kind) const {
    switch (kind) {
        case 0:  return L"folder-open.png";
        case 1:  return L"box.png";
        case 2:  return L"wooden-box.png";
        case 3:  return L"wooden-box.png";
        case 4:  return L"box.png";
        case 5:  return L"block.png";
        case 6:  return L"box.png";
        case 11: return L"document-attribute-b.png";
        case 12: return L"document-attribute-s.png";
        case 13: return L"document-attribute-i.png";
        case 14: return L"document-attribute-l.png";
        case 15: return L"document-attribute-f.png";
        case 16: return L"document-attribute-d.png";
        case 17: return L"edit-code-b.png";
        case 18: return L"edit-small-caps.png";
        case 19: return L"edit-list.png";
        case 20: return L"folder-open.png";
        case 21: return L"edit-code-i.png";
        case 22: return L"edit-code-l.png";
        case 23: return L"edit-code-s.png";
        default: return L"document-attribute-b.png";
    }
}

Windows::UI::Color MainWindow::colorForBucket(uint8_t bucket) const {
    switch (bucket) {
        case 1:  return { 255, 121, 192, 255 }; // #79C0FF Number
        case 2:  return { 255, 168, 209, 141 }; // #A8D18D String
        case 3:  return { 255, 210, 168, 255 }; // #D2A8FF Array
        case 4:  return { 255, 139, 148, 158 }; // #8B949E Container
        default: return { 255, 225, 228, 234 }; // #E1E4EA Default
    }
}

// ---- Tree Building & Lazy Expansion ----

TreeViewNode MainWindow::buildTreeNode(uint64_t nodeId) {
    TreeViewNode tvNode;
    auto viewOpt = m_ws.nodeView(nodeId);
    if (!viewOpt.has_value()) return tvNode;
    auto const& v = *viewOpt;

    StackPanel row;
    row.Orientation(Orientation::Horizontal);
    row.Spacing(6);
    row.Tag(box_value(nodeId));

    Image icon;
    icon.Width(16);
    icon.Height(16);
    icon.Source(loadIcon(iconFileForKind(v.kind)));
    row.Children().Append(icon);

    if (!v.tagPrefix.empty()) {
        TextBlock prefix;
        prefix.Text(v.tagPrefix);
        prefix.FontWeight(Microsoft::UI::Text::FontWeights::SemiBold());
        prefix.Foreground(SolidColorBrush(Windows::UI::Color{ 255, 216, 222, 233 }));
        prefix.VerticalAlignment(VerticalAlignment::Center);
        row.Children().Append(prefix);
    }

    TextBlock val;
    val.Text(v.valueDisplay);
    val.FontFamily(FontFamily(L"Cascadia Mono, Consolas, Courier New"));
    val.Foreground(SolidColorBrush(colorForBucket(v.valueColor)));
    val.VerticalAlignment(VerticalAlignment::Center);
    if (v.isScalar) {
        val.PointerPressed([this, nodeId](auto const&, PointerRoutedEventArgs const& e) {
            if (selectedNodeId() == nodeId) {
                beginInlineEdit(nodeId);
                e.Handled(true);
            }
        });
    }
    row.Children().Append(val);

    tvNode.Content(row);
    tvNode.IsExpanded(v.isExpanded);
    tvNode.HasUnrealizedChildren(v.hasChildrenOrExpandable && !v.isExpanded);

    m_idToNode[nodeId] = tvNode;
    m_idToRowPanel[nodeId] = row;

    if (v.isExpanded) {
        populateChildren(tvNode, nodeId);
    }
    return tvNode;
}

void MainWindow::populateChildren(TreeViewNode const& tvNode, uint64_t nodeId) {
    tvNode.Children().Clear();
    for (uint64_t cid : m_ws.children(nodeId)) {
        tvNode.Children().Append(buildTreeNode(cid));
    }
    tvNode.HasUnrealizedChildren(false);
}

void MainWindow::rebuildTree() {
    m_idToNode.clear();
    m_idToRowPanel.clear();
    MainTreeView().RootNodes().Clear();
    for (uint64_t r : m_ws.roots()) {
        MainTreeView().RootNodes().Append(buildTreeNode(r));
    }
    updateEmptyState();
    updateToolStates();
}

void MainWindow::selectAndRevealNode(uint64_t nodeId) {
    if (nodeId == 0) return;
    std::vector<uint64_t> chain;
    uint64_t cur = nodeId;
    while (cur != 0) {
        chain.push_back(cur);
        cur = m_ws.parent(cur);
    }
    std::reverse(chain.begin(), chain.end());

    for (size_t i = 0; i + 1 < chain.size(); ++i) {
        m_ws.expandNode(chain[i]);
        auto it = m_idToNode.find(chain[i]);
        if (it != m_idToNode.end()) {
            populateChildren(it->second, chain[i]);
            it->second.IsExpanded(true);
        }
    }

    auto targetIt = m_idToNode.find(nodeId);
    if (targetIt != m_idToNode.end()) {
        MainTreeView().SelectedNode(targetIt->second);
    }
}

void MainWindow::beginInlineEdit(uint64_t nodeId) {
    auto viewOpt = m_ws.nodeView(nodeId);
    auto rowIt = m_idToRowPanel.find(nodeId);
    if (!viewOpt || !viewOpt->isScalar || rowIt == m_idToRowPanel.end()) return;

    auto row = rowIt->second;
    uint32_t lastIdx = row.Children().Size() - 1;
    auto origTextBlock = row.Children().GetAt(lastIdx).try_as<TextBlock>();
    if (!origTextBlock) return;

    TextBox editBox;
    editBox.Text(viewOpt->valueDisplay);
    editBox.FontFamily(FontFamily(L"Cascadia Mono, Consolas, Courier New"));
    editBox.MinWidth(140);
    editBox.Padding(Thickness{ 4, 2, 4, 2 });

    auto finished = std::make_shared<bool>(false);
    auto commit = [this, nodeId, row, lastIdx, origTextBlock, editBox, finished](bool apply) {
        if (*finished) return;
        *finished = true;
        if (apply) {
            int32_t res = m_ws.editScalar(nodeId, editBox.Text());
            if (res > 0) {
                if (auto nv = m_ws.nodeView(nodeId)) {
                    origTextBlock.Text(nv->valueDisplay);
                    setStatus(L"Updated value: " + nv->fullDisplay);
                }
                updateToolStates();
            } else if (res < 0) {
                setStatus(L"Error: " + m_ws.lastError());
            }
        }
        row.Children().SetAt(lastIdx, origTextBlock);
    };

    editBox.KeyDown([commit](auto const&, KeyRoutedEventArgs const& e) {
        if (e.Key() == Windows::System::VirtualKey::Enter) {
            commit(true);
            e.Handled(true);
        } else if (e.Key() == Windows::System::VirtualKey::Escape) {
            commit(false);
            e.Handled(true);
        }
    });
    editBox.LostFocus([commit](auto const&, RoutedEventArgs const&) {
        commit(true);
    });

    row.Children().SetAt(lastIdx, editBox);
    editBox.Focus(FocusState::Programmatic);
    editBox.SelectAll();
}

uint64_t MainWindow::nodeIdForTreeNode(TreeViewNode const& tvNode) const {
    if (!tvNode) return 0;
    if (auto sp = tvNode.Content().try_as<StackPanel>()) {
        return unbox_value_or<uint64_t>(sp.Tag(), 0);
    }
    return 0;
}

uint64_t MainWindow::selectedNodeId() const {
    return nodeIdForTreeNode(MainTreeView().SelectedNode());
}

void MainWindow::updateEmptyState() {
    bool empty = m_ws.roots().empty();
    EmptyDropCard().Visibility(empty ? Visibility::Visible : Visibility::Collapsed);
}

void MainWindow::updateToolStates() {
    uint64_t sel = selectedNodeId();
    auto caps = m_ws.capabilities(sel);

    auto applyBtn = [](Button const& b, bool enabled) {
        if (!b) return;
        b.IsEnabled(enabled);
        b.Opacity(enabled ? 1.0 : 0.28);
    };

    bool dirty = m_ws.hasUnsavedChanges();
    MenuSaveAll().IsEnabled(dirty);
    MenuSaveAs().IsEnabled(caps.can_refresh);
    MenuRefresh().IsEnabled(caps.can_refresh);
    MenuCloseRoot().IsEnabled(sel != 0 && m_ws.parent(sel) == 0);

    MenuCut().IsEnabled(caps.can_cut);
    MenuCopy().IsEnabled(caps.can_copy);
    MenuPaste().IsEnabled(caps.can_paste);
    MenuRename().IsEnabled(caps.can_rename);
    MenuEditValue().IsEnabled(caps.can_edit_value);
    MenuDelete().IsEnabled(caps.can_delete);
    MenuMoveUp().IsEnabled(caps.can_move_up);
    MenuMoveDown().IsEnabled(caps.can_move_down);

    applyBtn(m_btnSave, dirty);
    applyBtn(m_btnRefresh, caps.can_refresh);
    applyBtn(m_btnCut, caps.can_cut);
    applyBtn(m_btnCopy, caps.can_copy);
    applyBtn(m_btnPaste, caps.can_paste);
    applyBtn(m_btnRename, caps.can_rename);
    applyBtn(m_btnEdit, caps.can_edit_value);
    applyBtn(m_btnDelete, caps.can_delete);

    for (auto& [t, btn] : m_tagButtons) {
        applyBtn(btn, (caps.can_add_mask & (1u << t)) != 0);
    }

    FormatText().Text(sel != 0 ? m_ws.nodeFormatSummary(sel) : L"");
}

void MainWindow::setStatus(hstring const& msg) {
    StatusText().Text(msg);
}

// ---- OS Clipboard ----

winrt::fire_and_forget MainWindow::writeToOsClipboard(std::vector<uint8_t> bytes) {
    if (bytes.empty()) co_return;
    try {
        DataPackage pkg;
        InMemoryRandomAccessStream stream;
        DataWriter writer(stream);
        writer.WriteBytes(bytes);
        co_await writer.StoreAsync();
        writer.DetachStream();
        stream.Seek(0);
        pkg.SetData(kClipboardFormat, stream);
        Clipboard::SetContent(pkg);
    } catch (...) {
    }
}

Windows::Foundation::IAsyncAction MainWindow::syncFromOsClipboardAsync() {
    try {
        auto view = Clipboard::GetContent();
        if (view && view.Contains(kClipboardFormat)) {
            auto obj = co_await view.GetDataAsync(kClipboardFormat);
            if (auto stream = obj.try_as<IRandomAccessStream>()) {
                uint32_t size = static_cast<uint32_t>(stream.Size());
                if (size > 0) {
                    DataReader reader(stream.GetInputStreamAt(0));
                    co_await reader.LoadAsync(size);
                    std::vector<uint8_t> buf(size);
                    reader.ReadBytes(buf);
                    m_ws.setClipboardBytes(buf);
                }
            }
        }
    } catch (...) {
    }
}

// ---- CLI & Drag/Drop ----

void MainWindow::OpenPathFromCli(hstring const& rawPath) {
    auto clean = redstone::RustWorkspace::normalizeCliPath(rawPath);
    if (clean.empty()) return;
    uint64_t rootId = m_ws.openPath(clean);
    if (rootId != 0) {
        rebuildTree();
        selectAndRevealNode(rootId);
        setStatus(L"Opened: " + hstring{ std::filesystem::path(clean.c_str()).filename().wstring() });
    } else {
        setStatus(L"Error: " + m_ws.lastError());
    }
}

void MainWindow::RootGrid_DragOver(IInspectable const&, DragEventArgs const& e) {
    if (e.DataView().Contains(StandardDataFormats::StorageItems())) {
        e.AcceptedOperation(DataPackageOperation::Copy);
    }
}

winrt::fire_and_forget MainWindow::RootGrid_Drop(IInspectable const&, DragEventArgs const& e) {
    if (!e.DataView().Contains(StandardDataFormats::StorageItems())) co_return;
    auto items = co_await e.DataView().GetStorageItemsAsync();
    int opened = 0;
    uint64_t lastRoot = 0;
    hstring lastName;
    for (auto const& item : items) {
        uint64_t id = m_ws.openPath(item.Path());
        if (id != 0) {
            lastRoot = id;
            lastName = item.Name();
            ++opened;
        }
    }
    if (opened > 0) {
        rebuildTree();
        selectAndRevealNode(lastRoot);
        setStatus(opened == 1 ? (L"Opened: " + lastName) : (L"Opened " + to_hstring(opened) + L" items."));
    }
}

// ---- File Operations ----

winrt::fire_and_forget MainWindow::NewFile_Click(IInspectable const&, RoutedEventArgs const&) {
    FileSavePicker picker;
    if (m_hwnd) picker.as<::IInitializeWithWindow>()->Initialize(m_hwnd);
    picker.SuggestedFileName(L"new.nbt");
    picker.FileTypeChoices().Insert(L"Uncompressed NBT File", single_threaded_vector<hstring>(std::vector<hstring>{ L".nbt" }));
    picker.FileTypeChoices().Insert(L"GZip-compressed NBT File", single_threaded_vector<hstring>(std::vector<hstring>{ L".dat", L".nbt" }));

    auto file = co_await picker.PickSaveFileAsync();
    if (!file) co_return;
    uint8_t comp = (file.FileType() == L".dat") ? 1 : 0;
    uint64_t id = m_ws.createNewNbtFile(file.Path(), comp);
    if (id != 0) {
        rebuildTree();
        selectAndRevealNode(id);
        setStatus(L"Created: " + file.Name());
    } else {
        setStatus(L"Error: " + m_ws.lastError());
    }
}

winrt::fire_and_forget MainWindow::OpenFile_Click(IInspectable const&, RoutedEventArgs const&) {
    FileOpenPicker picker;
    if (m_hwnd) picker.as<::IInitializeWithWindow>()->Initialize(m_hwnd);
    for (auto ext : { L"*", L".dat", L".nbt", L".mca", L".mcr", L".schematic", L".schem", L".litematic", L".mcstructure" }) {
        picker.FileTypeFilter().Append(ext);
    }
    auto file = co_await picker.PickSingleFileAsync();
    if (file) {
        OpenPathFromCli(file.Path());
    }
}

winrt::fire_and_forget MainWindow::OpenFolder_Click(IInspectable const&, RoutedEventArgs const&) {
    FolderPicker picker;
    if (m_hwnd) picker.as<::IInitializeWithWindow>()->Initialize(m_hwnd);
    picker.FileTypeFilter().Append(L"*");
    auto folder = co_await picker.PickSingleFolderAsync();
    if (folder) {
        OpenPathFromCli(folder.Path());
    }
}

void MainWindow::OpenMinecraftSaves_Click(IInspectable const& s, RoutedEventArgs const& e) {
    auto dir = redstone::RustWorkspace::defaultMinecraftSavesDir();
    if (!dir.empty() && std::filesystem::exists(dir.c_str())) {
        OpenPathFromCli(dir);
    } else {
        OpenFolder_Click(s, e);
    }
}

winrt::fire_and_forget MainWindow::CloseRoot_Click(IInspectable const&, RoutedEventArgs const&) {
    uint64_t sel = selectedNodeId();
    if (sel == 0 || m_ws.parent(sel) != 0) co_return;
    if (auto v = m_ws.nodeView(sel); v && v->isModified) {
        ContentDialog dlg;
        dlg.XamlRoot(RootGrid().XamlRoot());
        dlg.Title(box_value(L"Unsaved Changes"));
        dlg.Content(box_value(L"Close without saving?"));
        dlg.PrimaryButtonText(L"Close");
        dlg.CloseButtonText(L"Cancel");
        if (co_await dlg.ShowAsync() != ContentDialogResult::Primary) co_return;
    }
    if (m_ws.closeRoot(sel)) {
        rebuildTree();
        setStatus(L"Closed root.");
    }
}

void MainWindow::SaveAll_Click(IInspectable const&, RoutedEventArgs const&) {
    int64_t saved = m_ws.saveAll();
    if (saved >= 0) {
        updateToolStates();
        setStatus(saved > 0 ? (L"Saved " + to_hstring(saved) + L" modified item(s).") : L"No modifications to save.");
    } else {
        setStatus(L"Save failed: " + m_ws.lastError());
    }
}

winrt::fire_and_forget MainWindow::SaveAs_Click(IInspectable const&, RoutedEventArgs const&) {
    uint64_t target = selectedNodeId();
    if (target == 0) {
        auto r = m_ws.roots();
        if (!r.empty()) target = r[0];
    }
    if (target == 0) co_return;

    FileSavePicker picker;
    if (m_hwnd) picker.as<::IInitializeWithWindow>()->Initialize(m_hwnd);
    picker.SuggestedFileName(L"export.nbt");
    picker.FileTypeChoices().Insert(L"GZip-compressed NBT File", single_threaded_vector<hstring>(std::vector<hstring>{ L".dat", L".nbt" }));
    picker.FileTypeChoices().Insert(L"Uncompressed NBT File", single_threaded_vector<hstring>(std::vector<hstring>{ L".nbt" }));

    auto file = co_await picker.PickSaveFileAsync();
    if (!file) co_return;
    uint8_t comp = (file.FileType() == L".dat") ? 1 : 0;
    if (m_ws.saveAs(target, file.Path(), comp) != 0) {
        rebuildTree();
        setStatus(L"Saved as: " + file.Name());
    } else {
        setStatus(L"Save As failed: " + m_ws.lastError());
    }
}

void MainWindow::Refresh_Click(IInspectable const&, RoutedEventArgs const&) {
    uint64_t sel = selectedNodeId();
    if (sel != 0) {
        uint64_t refId = m_ws.refreshNode(sel);
        rebuildTree();
        if (refId != 0) selectAndRevealNode(refId);
    } else {
        for (uint64_t r : m_ws.roots()) m_ws.refreshNode(r);
        rebuildTree();
    }
    setStatus(L"Refreshed.");
}

void MainWindow::Exit_Click(IInspectable const&, RoutedEventArgs const&) {
    Close();
}

// ---- Edit Operations ----

void MainWindow::Cut_Click(IInspectable const&, RoutedEventArgs const&) {
    uint64_t sel = selectedNodeId();
    if (sel == 0) return;
    auto bytes = m_ws.cutNode(sel);
    if (!bytes.empty()) {
        writeToOsClipboard(bytes);
        rebuildTree();
        setStatus(L"Cut tag.");
    }
}

void MainWindow::Copy_Click(IInspectable const&, RoutedEventArgs const&) {
    uint64_t sel = selectedNodeId();
    if (sel == 0) return;
    auto bytes = m_ws.copyNode(sel);
    if (!bytes.empty()) {
        writeToOsClipboard(bytes);
        updateToolStates();
        setStatus(L"Copied tag.");
    }
}

winrt::fire_and_forget MainWindow::Paste_Click(IInspectable const&, RoutedEventArgs const&) {
    co_await syncFromOsClipboardAsync();
    uint64_t newId = m_ws.pasteInto(selectedNodeId());
    if (newId != 0) {
        rebuildTree();
        selectAndRevealNode(newId);
        setStatus(L"Pasted tag.");
    } else {
        setStatus(m_ws.lastError());
    }
}

winrt::fire_and_forget MainWindow::Rename_Click(IInspectable const&, RoutedEventArgs const&) {
    uint64_t sel = selectedNodeId();
    if (sel == 0) co_return;
    auto viewOpt = m_ws.nodeView(sel);
    if (!viewOpt) co_return;
    bool allowEmpty = (viewOpt->kind == 1);
    uint64_t parentId = m_ws.parent(sel);
    hstring curName = m_ws.nodeTagName(sel);

    StackPanel content;
    content.Spacing(8);
    TextBox nameBox;
    nameBox.Text(curName);
    nameBox.SelectAll();
    TextBlock errLbl;
    errLbl.Foreground(SolidColorBrush(Windows::UI::Color{ 255, 248, 81, 73 }));
    errLbl.Visibility(Visibility::Collapsed);
    content.Children().Append(nameBox);
    content.Children().Append(errLbl);

    ContentDialog dlg;
    dlg.XamlRoot(RootGrid().XamlRoot());
    dlg.Title(box_value(L"Rename Tag"));
    dlg.Content(content);
    dlg.PrimaryButtonText(L"Rename");
    dlg.CloseButtonText(L"Cancel");
    dlg.DefaultButton(ContentDialogButton::Primary);

    nameBox.TextChanged([this, parentId, curName, allowEmpty, nameBox, errLbl, dlg](auto const&, auto const&) {
        if (allowEmpty) {
            dlg.IsPrimaryButtonEnabled(true);
            errLbl.Visibility(Visibility::Collapsed);
            return;
        }
        bool ok = m_ws.validateTagName(parentId, curName, nameBox.Text());
        dlg.IsPrimaryButtonEnabled(ok);
        errLbl.Text(ok ? L"" : m_ws.lastError());
        errLbl.Visibility(ok ? Visibility::Collapsed : Visibility::Visible);
    });

    if (co_await dlg.ShowAsync() == ContentDialogResult::Primary) {
        if (m_ws.renameNode(sel, nameBox.Text())) {
            rebuildTree();
            selectAndRevealNode(sel);
            setStatus(L"Renamed to '" + nameBox.Text() + L"'.");
        } else {
            setStatus(m_ws.lastError());
        }
    }
}

winrt::fire_and_forget MainWindow::EditValue_Click(IInspectable const&, RoutedEventArgs const&) {
    uint64_t sel = selectedNodeId();
    if (sel == 0) co_return;
    auto viewOpt = m_ws.nodeView(sel);
    if (!viewOpt) co_return;

    if (viewOpt->isScalar) {
        beginInlineEdit(sel);
        co_return;
    }
    if (viewOpt->isContainer) {
        if (auto it = m_idToNode.find(sel); it != m_idToNode.end()) {
            it->second.IsExpanded(!it->second.IsExpanded());
        }
        co_return;
    }
    if (viewOpt->isArray) {
        auto dataOpt = m_ws.arrayEditString(sel);
        if (!dataOpt) co_return;

        TextBox editor;
        editor.AcceptsReturn(true);
        editor.TextWrapping(TextWrapping::Wrap);
        editor.FontFamily(FontFamily(L"Cascadia Mono, Consolas, Courier New"));
        editor.Height(220);
        editor.Width(440);
        editor.Text(*dataOpt);

        ContentDialog dlg;
        dlg.XamlRoot(RootGrid().XamlRoot());
        dlg.Title(box_value(L"Edit Array: " + m_ws.nodeTagName(sel)));
        dlg.Content(editor);
        dlg.PrimaryButtonText(L"Save");
        dlg.CloseButtonText(L"Cancel");

        if (co_await dlg.ShowAsync() == ContentDialogResult::Primary) {
            int32_t res = m_ws.editArray(sel, editor.Text());
            if (res > 0) {
                rebuildTree();
                selectAndRevealNode(sel);
                setStatus(L"Updated array.");
            } else if (res < 0) {
                setStatus(m_ws.lastError());
            }
        }
    }
}

void MainWindow::Delete_Click(IInspectable const&, RoutedEventArgs const&) {
    uint64_t sel = selectedNodeId();
    if (sel == 0) return;
    if (m_ws.deleteNode(sel)) {
        rebuildTree();
        setStatus(L"Deleted.");
    } else {
        setStatus(m_ws.lastError());
    }
}

void MainWindow::MoveUp_Click(IInspectable const&, RoutedEventArgs const&) {
    uint64_t sel = selectedNodeId();
    if (sel != 0 && m_ws.moveListItem(sel, -1)) {
        rebuildTree();
        selectAndRevealNode(sel);
    }
}

void MainWindow::MoveDown_Click(IInspectable const&, RoutedEventArgs const&) {
    uint64_t sel = selectedNodeId();
    if (sel != 0 && m_ws.moveListItem(sel, 1)) {
        rebuildTree();
        selectAndRevealNode(sel);
    }
}

winrt::fire_and_forget MainWindow::addTagAsync(uint8_t tagType) {
    uint64_t target = m_ws.targetContainerForNewTag(selectedNodeId(), tagType);
    if (target == 0) {
        setStatus(L"Select a compatible container first.");
        co_return;
    }

    bool hasName = m_ws.containerRequiresName(target);
    bool isScalar = (tagType >= 1 && tagType <= 6) || tagType == 8;
    bool isList = (tagType == 9);

    StackPanel content;
    content.Spacing(8);
    content.MinWidth(320);

    TextBox nameBox;
    if (hasName) {
        nameBox.Header(box_value(L"Name"));
        nameBox.PlaceholderText(L"Tag name");
        content.Children().Append(nameBox);
    }

    TextBox valBox;
    if (isScalar) {
        valBox.Header(box_value(L"Value"));
        valBox.Text((tagType == 5 || tagType == 6) ? L"0.0" : (tagType == 8 ? L"" : L"0"));
        content.Children().Append(valBox);
    }

    ComboBox listCombo;
    const std::pair<wchar_t const*, uint8_t> listOpts[] = {
        {L"Compound", 10}, {L"String", 8}, {L"Int", 3}, {L"Double", 6},
        {L"Float", 5}, {L"Byte", 1}, {L"Short", 2}, {L"Long", 4},
        {L"Byte Array", 7}, {L"Int Array", 11}, {L"Long Array", 12}, {L"List", 9},
    };
    if (isList) {
        listCombo.Header(box_value(L"Element Type"));
        for (auto const& [label, _] : listOpts) {
            listCombo.Items().Append(box_value(hstring{ label }));
        }
        listCombo.SelectedIndex(0);
        content.Children().Append(listCombo);
    }

    TextBlock errLbl;
    errLbl.Foreground(SolidColorBrush(Windows::UI::Color{ 255, 248, 81, 73 }));
    errLbl.Visibility(Visibility::Collapsed);
    content.Children().Append(errLbl);

    ContentDialog dlg;
    dlg.XamlRoot(RootGrid().XamlRoot());
    dlg.Title(box_value(L"Add " + tagTypeDisplayName(tagType)));
    dlg.Content(content);
    dlg.PrimaryButtonText(L"Add");
    dlg.CloseButtonText(L"Cancel");
    dlg.DefaultButton(ContentDialogButton::Primary);

    auto validate = [this, target, tagType, hasName, isScalar, nameBox, valBox, errLbl, dlg]() {
        bool ok = true;
        hstring err;
        if (hasName && !m_ws.validateTagName(target, std::nullopt, nameBox.Text())) {
            ok = false;
            err = m_ws.lastError();
        }
        if (ok && isScalar && !m_ws.validateScalarValue(tagType, valBox.Text())) {
            ok = false;
            err = m_ws.lastError();
        }
        dlg.IsPrimaryButtonEnabled(ok);
        errLbl.Text(err);
        errLbl.Visibility(ok ? Visibility::Collapsed : Visibility::Visible);
    };

    if (hasName) nameBox.TextChanged([validate](auto const&, auto const&) { validate(); });
    if (isScalar) valBox.TextChanged([validate](auto const&, auto const&) { validate(); });
    validate();

    if (co_await dlg.ShowAsync() == ContentDialogResult::Primary) {
        int idx = isList ? listCombo.SelectedIndex() : 0;
        uint8_t elemType = (idx >= 0 && idx < 12) ? listOpts[idx].second : 10;
        uint64_t newId = m_ws.createTagFromInputs(target, tagType, nameBox.Text(), hasName, valBox.Text(), elemType);
        if (newId != 0) {
            rebuildTree();
            selectAndRevealNode(newId);
            setStatus(L"Added " + tagTypeDisplayName(tagType) + L".");
        } else {
            setStatus(m_ws.lastError());
        }
    }
}

// ---- Search ----

void MainWindow::FocusSearch_Click(IInspectable const&, RoutedEventArgs const&) {
    SearchBox().Focus(FocusState::Programmatic);
    SearchBox().SelectAll();
}

void MainWindow::SearchBox_KeyDown(IInspectable const&, KeyRoutedEventArgs const& e) {
    if (e.Key() == Windows::System::VirtualKey::Enter) {
        runSearch();
        e.Handled(true);
    }
}

void MainWindow::runSearch() {
    auto q = SearchBox().Text();
    if (q.empty()) return;
    m_searchHits = m_ws.search(q, 2000);
    m_searchCursor = -1;

    SearchResultsList().Items().Clear();
    for (auto const& h : m_searchHits) {
        StackPanel item;
        item.Spacing(2);
        TextBlock top;
        top.Text(h.matchText);
        top.FontWeight(Microsoft::UI::Text::FontWeights::SemiBold());
        top.Foreground(SolidColorBrush(Windows::UI::Color{ 255, 88, 166, 255 }));
        TextBlock sub;
        sub.Text(h.displayPath);
        sub.FontSize(11);
        sub.Foreground(SolidColorBrush(Windows::UI::Color{ 255, 139, 148, 158 }));
        sub.TextWrapping(TextWrapping::Wrap);
        item.Children().Append(top);
        item.Children().Append(sub);
        SearchResultsList().Items().Append(item);
    }

    SearchResultsHeader().Text(L"Search Results (" + to_hstring(m_searchHits.size()) + L")");
    SearchResultsPanel().Visibility(m_searchHits.empty() ? Visibility::Collapsed : Visibility::Visible);
    setStatus(L"Found " + to_hstring(m_searchHits.size()) + L" match(es).");
    if (!m_searchHits.empty()) {
        FindNext_Click(nullptr, nullptr);
    }
}

void MainWindow::FindNext_Click(IInspectable const&, RoutedEventArgs const&) {
    if (m_searchHits.empty()) {
        if (!SearchBox().Text().empty()) runSearch();
        return;
    }
    m_searchCursor = (m_searchCursor + 1) % static_cast<int>(m_searchHits.size());
    SearchResultsList().SelectedIndex(m_searchCursor);
}

void MainWindow::CloseSearchResults_Click(IInspectable const&, RoutedEventArgs const&) {
    SearchResultsPanel().Visibility(Visibility::Collapsed);
}

void MainWindow::SearchResultsList_SelectionChanged(IInspectable const&, SelectionChangedEventArgs const&) {
    int idx = SearchResultsList().SelectedIndex();
    if (idx >= 0 && static_cast<size_t>(idx) < m_searchHits.size()) {
        m_searchCursor = idx;
        jumpToSearchHit(m_searchHits[static_cast<size_t>(idx)].index);
    }
}

void MainWindow::jumpToSearchHit(size_t index) {
    uint64_t nodeId = m_ws.navigateSearchHit(index);
    if (nodeId != 0) {
        rebuildTree();
        selectAndRevealNode(nodeId);
    }
}

// ---- View & Help ----

void MainWindow::setSortMode(uint8_t mode) {
    m_ws.setSortMode(mode);
    rebuildTree();
}

void MainWindow::SortContainersFirst_Click(IInspectable const&, RoutedEventArgs const&) { setSortMode(0); }
void MainWindow::SortAlphabetical_Click(IInspectable const&, RoutedEventArgs const&) { setSortMode(1); }
void MainWindow::SortTagType_Click(IInspectable const&, RoutedEventArgs const&) { setSortMode(2); }
void MainWindow::SortFileOrder_Click(IInspectable const&, RoutedEventArgs const&) { setSortMode(3); }

void MainWindow::ExpandAll_Click(IInspectable const&, RoutedEventArgs const&) {
    m_ws.expandAll(selectedNodeId(), 5);
    rebuildTree();
}

void MainWindow::CollapseAll_Click(IInspectable const&, RoutedEventArgs const&) {
    m_ws.collapseAll(selectedNodeId());
    rebuildTree();
}

winrt::fire_and_forget MainWindow::About_Click(IInspectable const&, RoutedEventArgs const&) {
    ContentDialog dlg;
    dlg.XamlRoot(RootGrid().XamlRoot());
    dlg.Title(box_value(L"About Redstone NBT"));
    dlg.Content(box_value(L"Redstone NBT — Version 2.0.0\n\nMinecraft NBT & World Editor for Java and Bedrock Edition.\nBased on Justin Aquadro's NBTExplorer.\nGNU GPLv3 — Copyright © 2026 Raul1x9"));
    dlg.CloseButtonText(L"Close");
    co_await dlg.ShowAsync();
}

// ---- TreeView Event Handlers ----

void MainWindow::MainTreeView_Expanding(TreeView const&, TreeViewExpandingEventArgs const& args) {
    uint64_t id = nodeIdForTreeNode(args.Node());
    if (id != 0 && args.Node().HasUnrealizedChildren()) {
        if (m_ws.expandNode(id)) {
            populateChildren(args.Node(), id);
        } else {
            setStatus(L"Error: " + m_ws.lastError());
        }
    }
}

void MainWindow::MainTreeView_Collapsed(TreeView const&, TreeViewCollapsedEventArgs const& args) {
    uint64_t id = nodeIdForTreeNode(args.Node());
    if (id != 0) {
        m_ws.collapseNode(id);
    }
}

void MainWindow::MainTreeView_SelectionChanged(TreeView const&, TreeViewSelectionChangedEventArgs const&) {
    updateToolStates();
}

void MainWindow::MainTreeView_DoubleTapped(IInspectable const& s, DoubleTappedRoutedEventArgs const&) {
    EditValue_Click(s, nullptr);
}

void MainWindow::MainTreeView_KeyDown(IInspectable const& s, KeyRoutedEventArgs const& e) {
    if (e.Key() == Windows::System::VirtualKey::Enter) {
        EditValue_Click(s, nullptr);
        e.Handled(true);
    }
}

void MainWindow::MainTreeView_RightTapped(IInspectable const&, RightTappedRoutedEventArgs const& e) {
    updateToolStates();
    uint64_t sel = selectedNodeId();
    auto caps = m_ws.capabilities(sel);

    MenuFlyout flyout;
    auto add = [&](wchar_t const* text, bool enabled, auto handler) {
        MenuFlyoutItem item;
        item.Text(text);
        item.IsEnabled(enabled);
        item.Click(handler);
        flyout.Items().Append(item);
    };

    add(L"Edit Value", caps.can_edit_value, [this](auto const& s, auto const& a) { EditValue_Click(s, a); });
    add(L"Rename", caps.can_rename, [this](auto const& s, auto const& a) { Rename_Click(s, a); });
    add(L"Delete", caps.can_delete, [this](auto const& s, auto const& a) { Delete_Click(s, a); });
    flyout.Items().Append(MenuFlyoutSeparator());
    add(L"Cut", caps.can_cut, [this](auto const& s, auto const& a) { Cut_Click(s, a); });
    add(L"Copy", caps.can_copy, [this](auto const& s, auto const& a) { Copy_Click(s, a); });
    add(L"Paste", caps.can_paste, [this](auto const& s, auto const& a) { Paste_Click(s, a); });

    MenuFlyoutSubItem addSub;
    addSub.Text(L"Add Tag");
    const std::pair<uint8_t, wchar_t const*> types[] = {
        {1, L"Byte"}, {2, L"Short"}, {3, L"Int"}, {4, L"Long"},
        {5, L"Float"}, {6, L"Double"}, {7, L"Byte Array"},
        {11, L"Int Array"}, {12, L"Long Array"}, {8, L"String"},
        {9, L"List"}, {10, L"Compound"},
    };
    for (auto const& [t, label] : types) {
        MenuFlyoutItem mi;
        mi.Text(label);
        mi.IsEnabled((caps.can_add_mask & (1u << t)) != 0);
        mi.Click([this, t](auto const&, auto const&) { addTagAsync(t); });
        addSub.Items().Append(mi);
    }
    flyout.Items().Append(MenuFlyoutSeparator());
    flyout.Items().Append(addSub);

    flyout.ShowAt(MainTreeView(), e.GetPosition(MainTreeView()));
}

} // namespace winrt::RedstoneNBT::implementation
