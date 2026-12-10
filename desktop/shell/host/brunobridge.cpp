#include "brunobridge.h"

#include <QClipboard>
#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QGuiApplication>
#include <QJSEngine>
#include <QJsonDocument>
#include <QNetworkReply>
#include <QProcess>
#include <QQmlEngine>
#include <QStandardPaths>
#include <QNetworkProxy>
#include <QRegularExpression>
#include <QUrl>

#include <unistd.h>

namespace {
QString runtimeDir()
{
    QString rt = qEnvironmentVariable("XDG_RUNTIME_DIR");
    if (rt.isEmpty())
        rt = QDir::tempPath() + QStringLiteral("/bruno-os-%1").arg(getuid());
    else
        rt += QStringLiteral("/bruno-os");
    return rt;
}

QString stateDir()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + QStringLiteral("/bruno-os/state");
}

QJSValue toJs(QJSEngine *engine, const QByteArray &data)
{
    QJsonParseError err;
    const auto doc = QJsonDocument::fromJson(data, &err);
    if (err.error != QJsonParseError::NoError)
        return QJSValue(QString::fromUtf8(data));
    return engine->toScriptValue(doc.toVariant());
}

// A desktop-file id may only contain these characters (no paths, no options).
bool validDesktopId(const QString &id)
{
    static const QRegularExpression re(QStringLiteral("^[A-Za-z0-9._-]+$"));
    return re.match(id).hasMatch();
}
} // namespace

BrunoBridge::BrunoBridge(QObject *parent)
    : QObject(parent)
{
    m_net.setProxy(QNetworkProxy::NoProxy);
    refreshAi();
}

QString BrunoBridge::version() const { return QStringLiteral(BRUNO_VERSION); }

QString BrunoBridge::userName() const
{
    const QString n = qEnvironmentVariable("USER");
    return n.isEmpty() ? QStringLiteral("usuário") : n;
}

bool BrunoBridge::liveSession() const
{
    return QFile::exists(QStringLiteral("/run/initramfs/live")) || QFile::exists(QStringLiteral("/usr/bin/liveinst")) && userName() == QStringLiteral("liveuser");
}

bool BrunoBridge::aiAvailable()
{
    return m_aiAvailable;
}

bool BrunoBridge::refreshAi()
{
    QFile ep(runtimeDir() + QStringLiteral("/ai-endpoint"));
    QFile tk(runtimeDir() + QStringLiteral("/ai-token"));
    bool ok = ep.open(QIODevice::ReadOnly) && tk.open(QIODevice::ReadOnly);
    if (ok) {
        m_endpoint = QString::fromUtf8(ep.readAll()).trimmed();
        m_token = tk.readAll().trimmed();
        // Only loopback endpoints are trusted.
        const QUrl u(m_endpoint);
        ok = u.scheme() == QStringLiteral("http") && (u.host() == QStringLiteral("127.0.0.1") || u.host() == QStringLiteral("::1"));
    }
    if (ok != m_aiAvailable) {
        m_aiAvailable = ok;
        emit aiAvailableChanged();
    }
    return ok;
}

QByteArray BrunoBridge::toJson(const QJSValue &body)
{
    QJSEngine *engine = qjsEngine(this);
    if (!engine || body.isUndefined() || body.isNull())
        return QByteArrayLiteral("{}");
    return engine->globalObject().property(QStringLiteral("JSON")).property(QStringLiteral("stringify")).call({body}).toString().toUtf8();
}

void BrunoBridge::request(const QString &method, const QString &path, const QJSValue &body, const QJSValue &callback)
{
    QJSEngine *engine = qjsEngine(this);
    if (!refreshAi()) {
        if (callback.isCallable())
            QJSValue(callback).call({0, QJSValue(QStringLiteral("BRUNO AI não está em execução"))});
        return;
    }
    QNetworkRequest req(QUrl(m_endpoint + path));
    req.setRawHeader("Authorization", "Bearer " + m_token);
    req.setHeader(QNetworkRequest::ContentTypeHeader, QStringLiteral("application/json"));
    const QByteArray payload = toJson(body);
    QNetworkReply *reply = m_net.sendCustomRequest(req, method.toUtf8(), method == QStringLiteral("GET") ? QByteArray() : payload);
    connect(reply, &QNetworkReply::finished, this, [reply, callback, engine]() {
        reply->deleteLater();
        const int status = reply->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt();
        if (callback.isCallable() && engine)
            QJSValue(callback).call({status, toJs(engine, reply->readAll())});
    });
}

QObject *BrunoBridge::stream(const QString &path, const QJSValue &body, const QJSValue &onEvent, const QJSValue &onDone)
{
    QJSEngine *engine = qjsEngine(this);
    if (!refreshAi()) {
        if (onDone.isCallable())
            QJSValue(onDone).call({0, QJSValue(QStringLiteral("BRUNO AI não está em execução"))});
        return nullptr;
    }
    QNetworkRequest req(QUrl(m_endpoint + path));
    req.setRawHeader("Authorization", "Bearer " + m_token);
    req.setHeader(QNetworkRequest::ContentTypeHeader, QStringLiteral("application/json"));
    req.setTransferTimeout(0);
    QNetworkReply *reply = m_net.post(req, toJson(body));
    auto buffer = std::make_shared<QByteArray>();
    connect(reply, &QIODevice::readyRead, this, [reply, buffer, onEvent, engine]() {
        buffer->append(reply->readAll());
        int nl;
        while ((nl = buffer->indexOf('\n')) >= 0) {
            const QByteArray line = buffer->left(nl).trimmed();
            buffer->remove(0, nl + 1);
            if (!line.isEmpty() && onEvent.isCallable() && engine)
                QJSValue(onEvent).call({toJs(engine, line)});
        }
    });
    connect(reply, &QNetworkReply::finished, this, [reply, onDone]() {
        reply->deleteLater();
        const int status = reply->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt();
        const QString err = reply->error() == QNetworkReply::NoError || reply->error() == QNetworkReply::OperationCanceledError ? QString() : reply->errorString();
        if (onDone.isCallable())
            QJSValue(onDone).call({status, err});
    });
    QQmlEngine::setObjectOwnership(reply, QQmlEngine::CppOwnership);
    return reply; // QML may call .abort()
}

bool BrunoBridge::launch(const QString &desktopId)
{
    if (!validDesktopId(desktopId))
        return false;
    const QString file = QStandardPaths::locate(QStandardPaths::ApplicationsLocation, desktopId + QStringLiteral(".desktop"));
    if (file.isEmpty())
        return false;
    // gio (glib2) is always present on Fedora and honours the desktop file.
    return QProcess::startDetached(QStringLiteral("gio"), {QStringLiteral("launch"), file});
}

bool BrunoBridge::openUrl(const QString &url)
{
    const QUrl u = QUrl::fromUserInput(url);
    if (!u.isValid() || !(u.scheme() == QStringLiteral("https") || u.scheme() == QStringLiteral("http") || u.isLocalFile()))
        return false;
    return QDesktopServices::openUrl(u);
}

bool BrunoBridge::flag(const QString &name) const
{
    return validDesktopId(name) && QFile::exists(stateDir() + QLatin1Char('/') + name);
}

void BrunoBridge::setFlag(const QString &name, bool value)
{
    if (!validDesktopId(name))
        return;
    QDir().mkpath(stateDir());
    QFile f(stateDir() + QLatin1Char('/') + name);
    if (value) {
        if (!f.open(QIODevice::WriteOnly))
            qWarning("cannot write %s", qPrintable(f.fileName()));
    } else
        f.remove();
}

void BrunoBridge::copyToClipboard(const QString &text)
{
    QGuiApplication::clipboard()->setText(text);
}
