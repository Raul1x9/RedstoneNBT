#pragma once

#include "App.xaml.g.h"

namespace winrt::RedstoneNBT::implementation {

struct App : AppT<App> {
    App();
    void OnLaunched(Microsoft::UI::Xaml::LaunchActivatedEventArgs const&);

private:
    winrt::Microsoft::UI::Xaml::Window window{ nullptr };
};

} // namespace winrt::RedstoneNBT::implementation
