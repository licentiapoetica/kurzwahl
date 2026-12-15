#include "helpers.h"

#include <QApplication>
#include <QDir>
#include <QFileInfo>
#include <QIcon>
#include <QLibraryInfo>
#include <QQuickStyle>
#include <QString>

void kwSetupApplication(rust::Str desktopFileName)
{
    const QString name = QString::fromUtf8(desktopFileName.data(), int(desktopFileName.size()));
    QGuiApplication::setDesktopFileName(name);
    // The app lives in the system tray; closing the window must not quit it.
    QGuiApplication::setQuitOnLastWindowClosed(false);
    QGuiApplication::setWindowIcon(QIcon::fromTheme(name, QIcon(QStringLiteral(":/qt/qml/Kurzwahl/qml/icons/kurzwahl.svg"))));

    // Follow the desktop: KDE's style where available, Fusion otherwise.
    // An explicit QT_QUICK_CONTROLS_STYLE still wins.
    if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE")) {
        const QString qml = QLibraryInfo::path(QLibraryInfo::QmlImportsPath);
        if (QFileInfo::exists(qml + QStringLiteral("/org/kde/desktop/qmldir"))) {
            QQuickStyle::setStyle(QStringLiteral("org.kde.desktop"));
        } else {
            QQuickStyle::setStyle(QStringLiteral("Fusion"));
        }
    }
}

#include <QQuickWindow>
#include <QImage>

void kwGrabWindows(rust::Str prefix)
{
    const QString p = QString::fromUtf8(prefix.data(), int(prefix.size()));
    int n = 0;
    for (QWindow *w : QGuiApplication::topLevelWindows()) {
        auto *qw = qobject_cast<QQuickWindow *>(w);
        if (qw && qw->isVisible())
            qw->grabWindow().save(p + QStringLiteral("-w%1.png").arg(n++));
    }
}
