// bruno-app — launches a BRUNO OS QML application:  bruno-app <welcome|calculator|ai>
#include "brunobridge.h"

#include <QDir>
#include <QFile>
#include <QFont>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QRegularExpression>

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    app.setOrganizationName(QStringLiteral("BRUNO OS"));
    app.setOrganizationDomain(QStringLiteral("brunoos.org"));
    QQuickStyle::setStyle(QStringLiteral("Basic"));

    const QStringList args = app.arguments();
    const QString name = args.size() > 1 ? args.at(1) : QStringLiteral("welcome");
    if (!QRegularExpression(QStringLiteral("^[a-z][a-z0-9-]*$")).match(name).hasMatch()) {
        qCritical("invalid application name");
        return 2;
    }

    // BRUNO_QML_DIR can point to a source checkout for development.
    QString base = qEnvironmentVariable("BRUNO_QML_DIR", QStringLiteral(BRUNO_QML_DIR));
    const QString mainQml = base + QStringLiteral("/apps/") + name + QStringLiteral("/main.qml");
    if (!QFile::exists(mainQml)) {
        qCritical("application '%s' not found in %s", qPrintable(name), qPrintable(base));
        return 1;
    }
    app.setApplicationName(QStringLiteral("bruno-") + name);
    app.setDesktopFileName(QStringLiteral("org.brunoos.") + name);
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("org.brunoos.") + name, QIcon::fromTheme(QStringLiteral("bruno-os"))));

    QFont f(QStringLiteral("Inter"));
    f.setPointSizeF(10.5);
    app.setFont(f);

    BrunoBridge bridge;
    QQmlApplicationEngine engine;
    engine.addImportPath(base + QStringLiteral("/qml"));
    engine.rootContext()->setContextProperty(QStringLiteral("Bruno"), &bridge);
    QObject::connect(&engine, &QQmlApplicationEngine::objectCreationFailed, &app, [] { QCoreApplication::exit(1); }, Qt::QueuedConnection);
    engine.load(QUrl::fromLocalFile(mainQml));
    return app.exec();
}
