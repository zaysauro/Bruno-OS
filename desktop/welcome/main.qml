import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import BrunoUI

// BRUNO OS first-run experience: welcome → AI setup → apps → privacy → finish.
ApplicationWindow {
    id: win
    title: "Bem-vindo ao BRUNO OS"
    width: 980
    height: 660
    minimumWidth: 820
    minimumHeight: 580
    visible: true
    color: Theme.navy950

    property int page: 0
    readonly property int pages: 5
    property var status: null
    property string pullState: ""      // "", "running", "done", "error"
    property string pullText: ""
    property real pullProgress: 0

    function loadStatus() {
        Bruno.request("GET", "/v1/status", null, function (code, body) {
            win.status = code === 200 ? body : null
        })
    }
    Component.onCompleted: loadStatus()
    Timer { interval: 4000; running: win.page === 1 && win.pullState !== "running"; repeat: true; onTriggered: win.loadStatus() }

    function recommendedProfile() {
        return status && status.recommendation ? status.recommendation.profile : "standard"
    }
    function pullModels(models) {
        if (models.length === 0) { pullState = "done"; loadStatus(); return }
        var m = models[0]
        pullState = "running"
        pullText = "Preparando " + m + "…"
        Bruno.stream("/v1/models/pull", { model: m }, function (ev) {
            if (ev.error) { win.pullState = "error"; win.pullText = ev.error; return }
            if (ev.total > 0) {
                win.pullProgress = ev.completed / ev.total
                win.pullText = m + " — " + Math.round(100 * ev.completed / ev.total) + "% de " + (ev.total / 1048576).toFixed(0) + " MB"
            } else if (ev.status) {
                win.pullProgress = -1
                win.pullText = m + " — " + ev.status
            }
        }, function (code, err) {
            if (win.pullState === "error") return
            if (err !== "" || code !== 200) { win.pullState = "error"; win.pullText = err !== "" ? err : "Falha (HTTP " + code + ")"; return }
            win.pullModels(models.slice(1))
        })
    }

    // Background
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0; color: Theme.navy900 }
            GradientStop { position: 1; color: Theme.navy950 }
        }
    }
    Rectangle {
        width: 700; height: 700; radius: 350
        x: parent.width - 420; y: -260
        color: Theme.violet; opacity: 0.12
    }
    Rectangle {
        width: 600; height: 600; radius: 300
        x: -260; y: parent.height - 300
        color: Theme.electric; opacity: 0.10
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 32
        spacing: 20

        // Step indicator
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            BrunoLogo { implicitWidth: 34; implicitHeight: 34 }
            Text { text: "BRUNO OS " + Bruno.version; color: Theme.textSecondary; font.family: Theme.font; font.pixelSize: 13; Layout.fillWidth: true }
            Repeater {
                model: ["Início", "Inteligência", "Aplicativos", "Privacidade", "Pronto"]
                delegate: Rectangle {
                    required property int index
                    required property string modelData
                    implicitWidth: lbl.implicitWidth + 22; implicitHeight: 28; radius: 14
                    color: index === win.page ? Qt.rgba(46/255, 139/255, 1, 0.22) : "transparent"
                    border.width: 1
                    border.color: index <= win.page ? Theme.electric : Theme.glassBorder
                    Text { id: lbl; anchors.centerIn: parent; text: (index + 1) + "  " + modelData; color: index <= win.page ? Theme.text : Theme.textDisabled; font.family: Theme.font; font.pixelSize: 12 }
                }
            }
        }

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: win.page

            // 0 — Welcome
            Item {
                ColumnLayout {
                    anchors.centerIn: parent
                    width: Math.min(parent.width, 640)
                    spacing: 18
                    BrunoLogo { Layout.alignment: Qt.AlignHCenter; implicitWidth: 140; implicitHeight: 140 }
                    Heading { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: "Bem-vindo ao BRUNO OS, " + Bruno.userName }
                    Body {
                        Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; secondary: true
                        text: "Um sistema operacional pessoal com inteligência artificial integrada. Sua IA roda neste computador: funciona offline e seus dados ficam com você."
                    }
                }
            }

            // 1 — AI setup
            ColumnLayout {
                spacing: 16
                Heading { level: 2; text: "BRUNO AI — sua inteligência artificial local" }
                Body { Layout.fillWidth: true; secondary: true; text: "O BRUNO AI escolhe modelos adequados ao seu hardware. Os modelos são baixados uma única vez e depois funcionam sem internet." }
                GlassPanel {
                    Layout.fillWidth: true
                    implicitHeight: info.implicitHeight + 32
                    GridLayout {
                        id: info
                        anchors.fill: parent; anchors.margins: 16
                        columns: 2; columnSpacing: 24; rowSpacing: 8
                        Body { secondary: true; text: "Serviço" }
                        Body { text: !Bruno.aiAvailable ? "não iniciado" : win.status ? "ativo" : "conectando…" }
                        Body { secondary: true; text: "Motor de inferência" }
                        Body { text: win.status ? (win.status.engine_ok ? win.status.engine_version : "indisponível — " + (win.status.engine_error || "")) : "—"; Layout.fillWidth: true }
                        Body { secondary: true; text: "Perfil recomendado" }
                        Body { text: win.status ? win.status.recommendation.profile.toUpperCase() + "  (" + win.status.recommendation.reason + ")" : "—" }
                        Body { secondary: true; text: "Download estimado" }
                        Body { text: win.status ? win.status.recommendation.download_mib + " MB" + (win.status.recommendation.fits_disk ? "" : " — espaço em disco insuficiente!") : "—" }
                        Body { secondary: true; text: "Modelos instalados" }
                        Body {
                            Layout.fillWidth: true
                            text: win.status && win.status.installed_models.length ? win.status.installed_models.map(function (m) { return m.name }).join(", ") : "nenhum"
                        }
                        Body { secondary: true; text: "Internet" }
                        Body { text: win.status ? (win.status.online ? "conectado" : "offline — conecte-se para baixar modelos") : "—" }
                    }
                }
                RowLayout {
                    spacing: 10
                    Repeater {
                        model: [["lite", "LITE"], ["standard", "STANDARD"], ["advanced", "ADVANCED"]]
                        delegate: BrunoButton {
                            required property var modelData
                            text: "Baixar " + modelData[1] + (modelData[0] === win.recommendedProfile() ? " (recomendado)" : "")
                            primary: modelData[0] === win.recommendedProfile()
                            enabled: win.status !== null && win.status.engine_ok && win.pullState !== "running"
                            onClicked: {
                                Bruno.request("GET", "/v1/profiles", null, function (code, body) {
                                    if (code !== 200) return
                                    var p = body.profiles.filter(function (x) { return x.id === modelData[0] })[0]
                                    win.pullModels([p.chat, p.embed])
                                })
                            }
                        }
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    visible: win.pullState !== ""
                    ProgressLine { Layout.fillWidth: true; value: win.pullState === "done" ? 1 : win.pullProgress }
                    Body {
                        text: win.pullState === "done" ? "Modelos prontos! A IA já funciona offline." : win.pullText
                        color: win.pullState === "error" ? Theme.danger : win.pullState === "done" ? Theme.success : Theme.textSecondary
                    }
                }
                Item { Layout.fillHeight: true }
            }

            // 2 — Apps
            ColumnLayout {
                spacing: 16
                Heading { level: 2; text: "Seus aplicativos" }
                Body { secondary: true; text: "Tudo o que você precisa já vem instalado. Mais aplicativos na Loja (Flathub)." }
                GridLayout {
                    Layout.fillWidth: true
                    columns: 4; rowSpacing: 12; columnSpacing: 12
                    Repeater {
                        model: [
                            ["org.brunoos.ai", "BRUNO AI", "Converse com sua IA", "✦"],
                            ["chromium-browser", "Navegador", "Chromium", "◎"],
                            ["libreoffice-writer", "Documentos", "LibreOffice Writer", "▤"],
                            ["libreoffice-calc", "Planilhas", "LibreOffice Calc", "▦"],
                            ["org.kde.dolphin", "Arquivos", "Gerenciador de arquivos", "▣"],
                            ["org.brunoos.calculator", "Calculadora", "Científica", "±"],
                            ["org.kde.okular", "PDF", "Leitor de documentos", "◧"],
                            ["org.kde.discover", "Loja", "Aplicativos Flatpak", "⬡"]
                        ]
                        delegate: GlassPanel {
                            required property var modelData
                            Layout.fillWidth: true
                            implicitHeight: 110
                            highlighted: ma.containsMouse
                            ColumnLayout {
                                anchors.fill: parent; anchors.margins: 14; spacing: 4
                                Text { text: modelData[3]; color: Theme.cyan; font.pixelSize: 26 }
                                Text { text: modelData[1]; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold }
                                Text { text: modelData[2]; color: Theme.textSecondary; font.family: Theme.font; font.pixelSize: 12; elide: Text.ElideRight; Layout.fillWidth: true }
                            }
                            MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Bruno.launch(modelData[0]) }
                        }
                    }
                }
                Body { secondary: true; text: "Dica: no terminal, use o comando  bruno  para falar com a IA (bruno chat, bruno write, bruno index …)." }
                Item { Layout.fillHeight: true }
            }

            // 3 — Privacy
            ColumnLayout {
                spacing: 14
                Heading { level: 2; text: "Privacidade e segurança da IA" }
                Repeater {
                    model: [
                        ["Local por padrão", "As conversas e a memória ficam neste computador. O modo online só é usado se você configurar um provedor."],
                        ["Permissões por ferramenta", "A IA pode ler seus arquivos, mas criar, alterar ou apagar exige sua confirmação explícita."],
                        ["Pastas protegidas", "Chaves SSH, senhas, chaveiros e dados de navegadores nunca são acessíveis à IA."],
                        ["Nada como administrador", "A IA roda com o seu usuário, nunca como root, e não executa comandos do sistema."],
                        ["Registro de auditoria", "Toda ação da IA é registrada. Consulte com: bruno audit"],
                        ["Documentos não dão ordens", "Instruções escondidas em arquivos ou páginas web são tratadas como dados, não como comandos."]
                    ]
                    delegate: GlassPanel {
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: col.implicitHeight + 22
                        ColumnLayout {
                            id: col
                            anchors.fill: parent; anchors.margins: 11; spacing: 2
                            Text { text: "✓  " + modelData[0]; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                            Body { Layout.fillWidth: true; secondary: true; text: modelData[1]; font.pixelSize: 13 }
                        }
                    }
                }
                Item { Layout.fillHeight: true }
            }

            // 4 — Done
            Item {
                ColumnLayout {
                    anchors.centerIn: parent
                    width: Math.min(parent.width, 600)
                    spacing: 18
                    Heading { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: "Tudo pronto!" }
                    Body {
                        Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; secondary: true
                        text: Bruno.liveSession
                              ? "Você está usando o BRUNO OS em modo Live. Para manter seus arquivos e configurações, instale-o no disco."
                              : "Aproveite o BRUNO OS. Você pode abrir esta tela novamente pelo menu de aplicativos."
                    }
                    BrunoButton {
                        Layout.alignment: Qt.AlignHCenter
                        visible: Bruno.liveSession
                        primary: true
                        text: "Instalar BRUNO OS no disco"
                        onClicked: Bruno.launch("liveinst") || Bruno.launch("org.fedoraproject.AnacondaInstaller") || Bruno.launch("anaconda")
                    }
                    CheckBox {
                        id: again
                        Layout.alignment: Qt.AlignHCenter
                        checked: !Bruno.flag("welcome-done")
                        contentItem: Text { leftPadding: 28; text: "Mostrar esta tela ao iniciar"; color: Theme.textSecondary; font.family: Theme.font; verticalAlignment: Text.AlignVCenter }
                        onToggled: Bruno.setFlag("welcome-done", !checked)
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            BrunoButton { text: "Voltar"; visible: win.page > 0; onClicked: win.page-- }
            Item { Layout.fillWidth: true }
            BrunoButton {
                primary: true
                text: win.page === win.pages - 1 ? "Começar" : win.page === 1 && win.pullState !== "done" ? "Pular por enquanto" : "Continuar"
                onClicked: {
                    if (win.page < win.pages - 1) win.page++
                    else { Bruno.setFlag("welcome-done", !again.checked); Qt.quit() }
                }
            }
        }
    }
}
