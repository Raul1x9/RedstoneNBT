#pragma once

#include "MainWindow.g.h"
#include "RustWorkspace.h"

namespace winrt::RedstoneNBT::implementation {

struct MainWindow : MainWindowT<MainWindow> {
    MainWindow();

    void OpenPathFromCli(winrt::hstring const& rawPath);

    // Drag & Drop
    void RootGrid_DragOver(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::DragEventArgs const& e);
    winrt::fire_and_forget RootGrid_Drop(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::DragEventArgs const& e);

    // File Menu
    winrt::fire_and_forget NewFile_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    winrt::fire_and_forget OpenFile_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    winrt::fire_and_forget OpenFolder_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void OpenMinecraftSaves_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    winrt::fire_and_forget CloseRoot_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void SaveAll_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    winrt::fire_and_forget SaveAs_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void Refresh_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void Exit_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);

    // Edit Menu
    void Cut_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void Copy_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    winrt::fire_and_forget Paste_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    winrt::fire_and_forget Rename_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    winrt::fire_and_forget EditValue_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void Delete_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void MoveUp_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void MoveDown_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);

    // Search
    void FocusSearch_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void SearchBox_KeyDown(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::Input::KeyRoutedEventArgs const& e);
    void FindNext_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void CloseSearchResults_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void SearchResultsList_SelectionChanged(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::Controls::SelectionChangedEventArgs const&);

    // View
    void SortContainersFirst_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void SortAlphabetical_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void SortTagType_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void SortFileOrder_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void ExpandAll_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);
    void CollapseAll_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);

    // Help
    winrt::fire_and_forget About_Click(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::RoutedEventArgs const&);

    // TreeView events
    void MainTreeView_Expanding(winrt::Microsoft::UI::Xaml::Controls::TreeView const&, winrt::Microsoft::UI::Xaml::Controls::TreeViewExpandingEventArgs const& args);
    void MainTreeView_Collapsed(winrt::Microsoft::UI::Xaml::Controls::TreeView const&, winrt::Microsoft::UI::Xaml::Controls::TreeViewCollapsedEventArgs const& args);
    void MainTreeView_SelectionChanged(winrt::Microsoft::UI::Xaml::Controls::TreeView const&, winrt::Microsoft::UI::Xaml::Controls::TreeViewSelectionChangedEventArgs const&);
    void MainTreeView_DoubleTapped(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::Input::DoubleTappedRoutedEventArgs const&);
    void MainTreeView_RightTapped(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::Input::RightTappedRoutedEventArgs const& e);
    void MainTreeView_KeyDown(winrt::Windows::Foundation::IInspectable const&, winrt::Microsoft::UI::Xaml::Input::KeyRoutedEventArgs const& e);

private:
    void buildToolbar();
    void setupWindowChrome();
    winrt::Microsoft::UI::Xaml::Controls::TreeViewNode buildTreeNode(uint64_t nodeId);
    void populateChildren(winrt::Microsoft::UI::Xaml::Controls::TreeViewNode const& tvNode, uint64_t nodeId);
    void rebuildTree();
    void selectAndRevealNode(uint64_t nodeId);
    void beginInlineEdit(uint64_t nodeId);

    uint64_t selectedNodeId() const;
    uint64_t nodeIdForTreeNode(winrt::Microsoft::UI::Xaml::Controls::TreeViewNode const& tvNode) const;
    void updateToolStates();
    void updateEmptyState();
    void setStatus(winrt::hstring const& msg);
    void setSortMode(uint8_t mode);
    void runSearch();
    void jumpToSearchHit(size_t index);
    winrt::fire_and_forget addTagAsync(uint8_t tagType);
    winrt::fire_and_forget confirmUnsavedCloseAsync();

    winrt::Microsoft::UI::Xaml::Media::Imaging::BitmapImage loadIcon(wchar_t const* filename);
    wchar_t const* iconFileForKind(uint8_t kind) const;
    winrt::Windows::UI::Color colorForBucket(uint8_t bucket) const;
    winrt::fire_and_forget writeToOsClipboard(std::vector<uint8_t> bytes);
    winrt::Windows::Foundation::IAsyncAction syncFromOsClipboardAsync();

    HWND m_hwnd{ nullptr };
    bool m_forceClosing{ false };
    std::wstring m_assetsDir;

    redstone::RustWorkspace m_ws;
    std::unordered_map<uint64_t, winrt::Microsoft::UI::Xaml::Controls::TreeViewNode> m_idToNode;
    std::unordered_map<uint64_t, winrt::Microsoft::UI::Xaml::Controls::StackPanel> m_idToRowPanel;
    std::vector<redstone::SearchHit> m_searchHits;
    int m_searchCursor{ -1 };

    // Toolbar buttons for live enable/disable
    winrt::Microsoft::UI::Xaml::Controls::Button m_btnSave{ nullptr };
    winrt::Microsoft::UI::Xaml::Controls::Button m_btnRefresh{ nullptr };
    winrt::Microsoft::UI::Xaml::Controls::Button m_btnCut{ nullptr };
    winrt::Microsoft::UI::Xaml::Controls::Button m_btnCopy{ nullptr };
    winrt::Microsoft::UI::Xaml::Controls::Button m_btnPaste{ nullptr };
    winrt::Microsoft::UI::Xaml::Controls::Button m_btnRename{ nullptr };
    winrt::Microsoft::UI::Xaml::Controls::Button m_btnEdit{ nullptr };
    winrt::Microsoft::UI::Xaml::Controls::Button m_btnDelete{ nullptr };
    std::unordered_map<uint8_t, winrt::Microsoft::UI::Xaml::Controls::Button> m_tagButtons;
};

} // namespace winrt::RedstoneNBT::implementation

namespace winrt::RedstoneNBT::factory_implementation {
struct MainWindow : MainWindowT<MainWindow, implementation::MainWindow> {};
} // namespace winrt::RedstoneNBT::factory_implementation
