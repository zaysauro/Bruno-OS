// BRUNO OS — bridge between QML apps and the system / BRUNO AI daemon.
#pragma once

#include <QJSValue>
#include <QNetworkAccessManager>
#include <QObject>
#include <QVariant>

class BrunoBridge : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString version READ version CONSTANT)
    Q_PROPERTY(QString userName READ userName CONSTANT)
    Q_PROPERTY(bool liveSession READ liveSession CONSTANT)
    Q_PROPERTY(bool aiAvailable READ aiAvailable NOTIFY aiAvailableChanged)

public:
    explicit BrunoBridge(QObject *parent = nullptr);

    QString version() const;
    QString userName() const;
    bool liveSession() const;
    bool aiAvailable();

    /// Re-reads the daemon endpoint and token from $XDG_RUNTIME_DIR/bruno-os.
    Q_INVOKABLE bool refreshAi();
    /// JSON request to BRUNO AI. callback(status:int, body:object|string)
    Q_INVOKABLE void request(const QString &method, const QString &path, const QJSValue &body, const QJSValue &callback);
    /// Streaming NDJSON request. onEvent(object) per line, onDone(status:int, error:string).
    Q_INVOKABLE QObject *stream(const QString &path, const QJSValue &body, const QJSValue &onEvent, const QJSValue &onDone);
    /// Launches an installed application by desktop-file id (e.g. "org.kde.dolphin").
    Q_INVOKABLE bool launch(const QString &desktopId);
    /// Opens a URL or file with the default handler.
    Q_INVOKABLE bool openUrl(const QString &url);
    /// First-run flags stored in ~/.config/bruno-os/state.
    Q_INVOKABLE bool flag(const QString &name) const;
    Q_INVOKABLE void setFlag(const QString &name, bool value);
    Q_INVOKABLE void copyToClipboard(const QString &text);

signals:
    void aiAvailableChanged();

private:
    QByteArray toJson(const QJSValue &body);
    QNetworkAccessManager m_net;
    QString m_endpoint;
    QByteArray m_token;
    bool m_aiAvailable = false;
};
