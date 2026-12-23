#include "pch.h"
#include "App.xaml.h"
#include "MainWindow.xaml.h"

using namespace winrt;
using namespace Microsoft::UI::Xaml;

namespace winrt::RedstoneNBT::implementation {

App::App() {
#if defined _DEBUG && !defined DISABLE_XAML_GENERATED_BREAK_ON_UNHANDLED_EXCEPTION
    UnhandledException([](IInspectable const&, UnhandledExceptionEventArgs const& e) {
        if (IsDebuggerPresent()) {
            __debugbreak();
        }
        e.Handled(true);
    });
#endif
}

void App::OnLaunched(LaunchActivatedEventArgs const&) {
    auto mainWin = make<MainWindow>();
    window = mainWin;

    // Parse Win32 CLI arguments (supports double-click file association & CLI paths)
    int argc = 0;
    LPWSTR* argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    if (argv) {
        auto impl = get_self<MainWindow>(mainWin);
        for (int i = 1; i < argc; ++i) {
            impl->OpenPathFromCli(hstring{ argv[i] });
        }
        LocalFree(argv);
    }

    window.Activate();
}

} // namespace winrt::RedstoneNBT::implementation
