import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import BrunoUI

// BRUNO AI — chat window with conversations, streaming answers, tool activity
// and confirmation cards for actions that change files.
ApplicationWindow {
    id: win
    title: "BRUNO AI"
    width: 1040
    height: 720
    minimumWidth: 560
    minimumHeight: 460
    visible: true
    color: Theme.navy950

    property string conversationId: ""
    property bool busy: false
    property var stream: null
    property var status: null
    property string mode: "auto"

    ListModel { id: messages }       // role, text, kind ("msg" | "tool" | "confirm" | "error"), actionId, state
    ListModel { id: conversations }

    function refresh() {
        Bruno.request("GET", "/v1/status", null, function (c, b) { win.status = c === 200 ? b : null })
        Bruno.request("GET", "/v1/conversations?limit=40", null, function (c, b) {
            if (c !== 200) return
            conversations.clear()
            b.conversations.forEach(function (x) { conversations.append({ cid: x.id, title: x.title }) })
        })
    }
    Component.onCompleted: {
        refresh()
        // Used by automated UI tests and demos.
        var demo = Qt.application.arguments.indexOf("--prompt")
        if (demo >= 0 && demo + 1 < Qt.application.arguments.length) send(Qt.application.arguments[demo + 1])
    }
    Timer { interval: 5000; running: true; repeat: true; onTriggered: if (!win.busy) Bruno.request("GET", "/v1/status", null, function (c, b) { win.status = c === 200 ? b : null }) }

    function openConversation(id) {
        if (busy) return
        conversationId = id
        messages.clear()
        Bruno.request("GET", "/v1/conversations/" + id, null, function (c, b) {
            if (c !== 200) return
            b.messages.forEach(function (m) { messages.append({ role: m.role, text: m.content, kind: "msg", actionId: "", state: "" }) })
            list.positionViewAtEnd()
        })
    }
    function newConversation() { if (!busy) { conversationId = ""; messages.clear() } }

    function send(text) {
        text = text.trim()
        if (text === "" || busy) return
        messages.append({ role: "user", text: text, kind: "msg", actionId: "", state: "" })
        messages.append({ role: "assistant", text: "", kind: "msg", actionId: "", state: "streaming" })
        var idx = messages.count - 1
        busy = true
        stream = Bruno.stream("/v1/chat", { message: text, conversation_id: conversationId || null, mode: mode }, function (ev) {
            switch (ev.type) {
            case "start": if (ev.conversation_id) win.conversationId = ev.conversation_id; break
            case "token": messages.setProperty(idx, "text", messages.get(idx).text + ev.text); break
            case "tool":
                messages.insert(idx, { role: "tool", text: ev.name + " — " + ev.status, kind: "tool", actionId: "", state: ev.status }); idx++
                break
            case "confirm":
                messages.insert(idx, { role: "tool", text: ev.summary, kind: "confirm", actionId: ev.id, state: "pending" }); idx++
                break
            case "error":
                messages.setProperty(idx, "text", ev.message); messages.setProperty(idx, "kind", "error"); break
            }
            list.positionViewAtEnd()
        }, function (code, err) {
            if (err !== "") { messages.setProperty(idx, "text", err); messages.setProperty(idx, "kind", "error") }
            messages.setProperty(idx, "state", "")
            win.busy = false
            win.stream = null
            win.refresh()
        })
        if (stream === null) { busy = false; messages.setProperty(idx, "text", "BRUNO AI não está em execução."); messages.setProperty(idx, "kind", "error") }
    }

    function decide(row, approve) {
        var id = messages.get(row).actionId
        Bruno.request("POST", "/v1/actions/" + id + (approve ? "/confirm" : "/reject"), {}, function (c, b) {
            if (approve) messages.setProperty(row, "state", c === 200 ? (b.result.status === "ok" ? "done" : "failed") : "expired")
            else messages.setProperty(row, "state", "rejected")
            if (approve && c === 200) messages.setProperty(row, "text", messages.get(row).text + "\n" + b.result.output)
        })
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        // Sidebar
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 250
            visible: win.width > 760
            color: Theme.navy900
            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 14
                spacing: 10
                RowLayout {
                    BrunoLogo { implicitWidth: 30; implicitHeight: 30 }
                    Text { text: "BRUNO AI"; color: Theme.text; font.family: Theme.font; font.pixelSize: 17; font.weight: Font.Bold }
                }
                BrunoButton { Layout.fillWidth: true; primary: true; text: "＋  Nova conversa"; onClicked: win.newConversation() }
                ListView {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 2
                    model: conversations
                    delegate: Rectangle {
                        required property string cid
                        required property string title
                        width: ListView.view.width
                        height: 36
                        radius: Theme.radiusSmall
                        color: cid === win.conversationId ? Theme.navy700 : hov.containsMouse ? Theme.hover : "transparent"
                        Text { anchors.fill: parent; anchors.leftMargin: 10; anchors.rightMargin: 8; verticalAlignment: Text.AlignVCenter; text: title; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                        MouseArea { id: hov; anchors.fill: parent; hoverEnabled: true; onClicked: win.openConversation(cid) }
                    }
                }
                // Engine status
                GlassPanel {
                    Layout.fillWidth: true
                    implicitHeight: st.implicitHeight + 20
                    ColumnLayout {
                        id: st
                        anchors.fill: parent; anchors.margins: 10; spacing: 4
                        RowLayout {
                            Rectangle { width: 8; height: 8; radius: 4; color: win.status && win.status.engine_ok ? Theme.success : Theme.danger }
                            Text { text: win.status ? (win.status.engine_ok ? win.status.engine_version : "motor indisponível") : "serviço parado"; color: Theme.textSecondary; font.family: Theme.font; font.pixelSize: 12 }
                        }
                        RowLayout {
                            Rectangle { width: 8; height: 8; radius: 4; color: win.status && win.status.online ? Theme.success : Theme.warning }
                            Text { text: win.status && win.status.online ? "online" : "offline"; color: Theme.textSecondary; font.family: Theme.font; font.pixelSize: 12 }
                        }
                        Text {
                            Layout.fillWidth: true; elide: Text.ElideRight
                            text: win.status ? "Perfil " + win.status.profile.name : ""
                            color: Theme.textDisabled; font.family: Theme.font; font.pixelSize: 11
                        }
                    }
                }
            }
        }

        // Chat area
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            ListView {
                id: list
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 10
                topMargin: 20; bottomMargin: 20
                model: messages

                Column {
                    anchors.centerIn: parent
                    visible: messages.count === 0
                    spacing: 14
                    width: Math.min(parent.width - 40, 520)
                    BrunoLogo { anchors.horizontalCenter: parent.horizontalCenter; implicitWidth: 96; implicitHeight: 96 }
                    Heading { width: parent.width; horizontalAlignment: Text.AlignHCenter; level: 2; text: "Como posso ajudar?" }
                    Body {
                        width: parent.width; horizontalAlignment: Text.AlignHCenter; secondary: true
                        text: win.status && win.status.installed_models.length === 0
                              ? "Nenhum modelo instalado ainda. Abra a tela de boas-vindas ou rode  bruno setup  no terminal."
                              : "Peça um texto, um resumo de um PDF, para procurar um arquivo ou organizar suas ideias."
                    }
                }

                delegate: Item {
                    id: row
                    required property int index
                    required property string role
                    required property string text
                    required property string kind
                    required property string state
                    width: ListView.view.width
                    height: bubble.height
                    readonly property bool mine: role === "user"

                    GlassPanel {
                        id: bubble
                        x: row.mine ? row.width - width - 24 : 24
                        width: Math.min(row.width * (row.kind === "msg" ? 0.78 : 0.6), Math.max(content.implicitWidth, 120) + 28)
                        height: content.implicitHeight + (actions.visible ? actions.height + 10 : 0) + 22
                        color: row.mine ? Qt.rgba(46/255, 139/255, 1, 0.20) : row.kind === "error" ? Qt.rgba(248/255, 113/255, 113/255, 0.15) : row.kind === "msg" ? Theme.glass : "transparent"
                        border.color: row.kind === "confirm" ? Theme.warning : Theme.glassBorder
                        TextEdit {
                            id: content
                            x: 14; y: 11
                            width: Math.min(implicitWidth, row.width * (row.kind === "msg" ? 0.78 : 0.6) - 28)
                            readOnly: true
                            selectByMouse: true
                            wrapMode: Text.Wrap
                            textFormat: row.role === "assistant" && row.kind === "msg" && row.state === "" ? TextEdit.MarkdownText : TextEdit.PlainText
                            text: row.kind === "tool" ? "⚙  " + row.text : row.kind === "confirm" ? "⚠  Confirmação necessária: " + row.text : (row.text === "" && row.state === "streaming" ? "…" : row.text)
                            color: row.kind === "tool" ? Theme.textDisabled : row.kind === "error" ? Theme.danger : Theme.text
                            font.family: Theme.font
                            font.pixelSize: row.kind === "tool" ? 12 : 15
                        }
                        RowLayout {
                            id: actions
                            visible: row.kind === "confirm"
                            x: 14
                            anchors.bottom: parent.bottom; anchors.bottomMargin: 10
                            spacing: 8
                            BrunoButton { text: "Permitir"; primary: true; visible: row.state === "pending"; onClicked: win.decide(row.index, true) }
                            BrunoButton { text: "Recusar"; visible: row.state === "pending"; onClicked: win.decide(row.index, false) }
                            Badge {
                                visible: row.state !== "pending"
                                text: ({ done: "executado", failed: "falhou", rejected: "recusado", expired: "expirado" })[row.state] || row.state
                                tone: row.state === "done" ? Theme.success : Theme.textSecondary
                            }
                        }
                    }
                }
            }

            // Composer
            GlassPanel {
                Layout.fillWidth: true
                Layout.margins: 16
                implicitHeight: Math.min(input.implicitHeight, 160) + 24
                radius: Theme.radiusLarge
                highlighted: input.activeFocus
                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 8
                    ComboBox {
                        id: modeBox
                        model: [{ value: "auto", text: "Auto" }, { value: "local", text: "Local" }, { value: "online", text: "Online" }]
                        textRole: "text"
                        valueRole: "value"
                        implicitWidth: 92
                        onActivated: win.mode = currentValue
                        contentItem: Text { leftPadding: 10; text: modeBox.displayText; color: Theme.textSecondary; font.family: Theme.font; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter }
                        background: Rectangle { radius: Theme.radiusSmall; color: Theme.navy800 }
                    }
                    ScrollView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        TextArea {
                            id: input
                            placeholderText: "Escreva para o BRUNO AI…  (Enter envia, Shift+Enter quebra linha)"
                            placeholderTextColor: Theme.textDisabled
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: 15
                            wrapMode: TextEdit.Wrap
                            background: null
                            focus: true
                            Keys.onReturnPressed: (ev) => {
                                if (ev.modifiers & Qt.ShiftModifier) { ev.accepted = false; return }
                                win.send(input.text); input.text = ""
                            }
                        }
                    }
                    BrunoButton {
                        text: win.busy ? "Parar" : "Enviar"
                        primary: !win.busy
                        onClicked: {
                            if (win.busy) { if (win.stream) win.stream.abort() }
                            else { win.send(input.text); input.text = "" }
                        }
                    }
                }
            }
        }
    }
}
