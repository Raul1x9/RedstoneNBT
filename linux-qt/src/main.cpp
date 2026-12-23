#include "MainWindow.h"

#include <QApplication>
#include <QElapsedTimer>
#include <QPalette>
#include <QStyleFactory>
#include <QTimer>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>

static long readVmRssKb() {
    std::ifstream f("/proc/self/status");
    std::string line;
    while (std::getline(f, line)) {
        if (line.rfind("VmRSS:", 0) == 0) {
            std::istringstream iss(line.substr(6));
            long kb = 0;
            iss >> kb;
            return kb;
        }
    }
    return 0;
}

int main(int argc, char* argv[]) {
    QElapsedTimer bootTimer;
    bootTimer.start();

    QApplication app(argc, argv);
    app.setApplicationName("Redstone NBT");
    app.setApplicationVersion("2.0.0");
    app.setOrganizationName("Raul1x9");
    app.setDesktopFileName("redstone-nbt");

    // Use native Fusion style with clean dark palette matching Redstone NBT
    app.setStyle(QStyleFactory::create("Fusion"));
    QPalette dark;
    dark.setColor(QPalette::Window, QColor("#1E1F22"));
    dark.setColor(QPalette::WindowText, QColor("#E1E4EA"));
    dark.setColor(QPalette::Base, QColor("#1A1B1E"));
    dark.setColor(QPalette::AlternateBase, QColor("#212328"));
    dark.setColor(QPalette::Text, QColor("#E1E4EA"));
    dark.setColor(QPalette::Button, QColor("#26282D"));
    dark.setColor(QPalette::ButtonText, QColor("#E1E4EA"));
    dark.setColor(QPalette::Highlight, QColor("#264468"));
    dark.setColor(QPalette::HighlightedText, QColor("#FFFFFF"));
    dark.setColor(QPalette::PlaceholderText, QColor("#6B7280"));
    app.setPalette(dark);

    MainWindow window;
    bool benchmarkStartup = false;

    const QStringList args = app.arguments();
    for (int i = 1; i < args.size(); ++i) {
        if (args[i] == "--benchmark-startup") {
            benchmarkStartup = true;
            continue;
        }
        window.openPathFromCli(args[i]);
    }

    window.show();

    if (benchmarkStartup) {
        QTimer::singleShot(0, &window, [&bootTimer, &app]() {
            qint64 elapsedMs = bootTimer.elapsed();
            long rssKb = readVmRssKb();
            std::cout << "QT6_STARTUP_BENCH: first_frame_ms=" << elapsedMs
                      << " idle_rss_kb=" << rssKb << std::endl;
            app.quit();
        });
    }

    return app.exec();
}
