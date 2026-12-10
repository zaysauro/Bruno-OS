import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Window
import BrunoUI
import "calc.js" as Calc

ApplicationWindow {
    id: win
    title: "Calculadora BRUNO"
    width: 380
    height: 600
    minimumWidth: 320
    minimumHeight: 520
    visible: true
    color: Theme.navy950

    property string expr: ""
    property string preview: ""
    property string error: ""
    property bool degrees: false
    property bool justEvaluated: false

    function updatePreview() {
        error = ""
        if (expr.trim() === "") { preview = ""; return }
        try { preview = Calc.format(Calc.evaluate(expr)) } catch (e) { preview = "" }
    }
    function press(k) {
        if (justEvaluated && /[0-9(π√a-z]/.test(k)) expr = ""
        justEvaluated = false
        expr += k
        updatePreview()
    }
    function backspace() { justEvaluated = false; expr = expr.slice(0, -1); updatePreview() }
    function clearAll() { expr = ""; preview = ""; error = ""; justEvaluated = false }
    function equals() {
        if (expr.trim() === "") return
        try {
            var r = Calc.format(Calc.evaluate(expr))
            history.insert(0, { e: expr, r: r })
            expr = r.replace(/\./g, "")
            preview = ""
            justEvaluated = true
        } catch (e) { error = e.message }
    }
    onDegreesChanged: { Calc.setDegrees(degrees); updatePreview() }

    ListModel { id: history }

    Shortcut { sequences: ["Return", "Enter", "="]; onActivated: win.equals() }
    Shortcut { sequence: "Backspace"; onActivated: win.backspace() }
    Shortcut { sequences: ["Escape", "Delete"]; onActivated: win.clearAll() }
    Shortcut { sequence: StandardKey.Copy; onActivated: Bruno.copyToClipboard(win.preview !== "" ? win.preview : win.expr) }

    Item {
        anchors.fill: parent
        focus: true
        Keys.onPressed: (ev) => {
            var t = ev.text
            if (t.length === 1 && "0123456789.,+-*/^()%!".indexOf(t) >= 0) { win.press(t); ev.accepted = true }
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 14
            spacing: 12

            RowLayout {
                Layout.fillWidth: true
                BrunoLogo { implicitWidth: 26; implicitHeight: 26; framed: false }
                Text { text: "Calculadora"; color: Theme.textSecondary; font.family: Theme.font; font.pixelSize: 14; Layout.fillWidth: true }
                Badge {
                    text: win.degrees ? "GRAUS" : "RAD"
                    tone: win.degrees ? Theme.violet : Theme.electric
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: win.degrees = !win.degrees }
                }
            }

            GlassPanel {
                Layout.fillWidth: true
                Layout.preferredHeight: 150
                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 16
                    spacing: 4
                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        model: history
                        verticalLayoutDirection: ListView.BottomToTop
                        delegate: Text {
                            width: ListView.view.width
                            horizontalAlignment: Text.AlignRight
                            text: model.e + " = " + model.r
                            color: Theme.textDisabled
                            font.family: Theme.font; font.pixelSize: 13
                            elide: Text.ElideLeft
                            MouseArea { anchors.fill: parent; onClicked: { win.expr = model.r; win.updatePreview() } }
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignRight
                        text: win.expr === "" ? "0" : win.expr
                        color: Theme.text
                        font.family: Theme.font; font.pixelSize: win.expr.length > 16 ? 24 : 34; font.weight: Font.Light
                        elide: Text.ElideLeft
                    }
                    Text {
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignRight
                        text: win.error !== "" ? win.error : (win.preview !== "" && !win.justEvaluated ? "= " + win.preview : " ")
                        color: win.error !== "" ? Theme.danger : Theme.cyan
                        font.family: Theme.font; font.pixelSize: 16
                        elide: Text.ElideLeft
                    }
                }
            }

            GridLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                columns: 5
                rowSpacing: 8
                columnSpacing: 8
                Repeater {
                    model: [
                        ["sin(", "sin"], ["cos(", "cos"], ["tan(", "tan"], ["ln(", "ln"], ["log(", "log"],
                        ["√(", "√"], ["^", "xʸ"], ["(", "("], [")", ")"], ["!", "n!"],
                        ["C", "C"], ["⌫", "⌫"], ["%", "%"], ["÷", "÷"], ["π", "π"],
                        ["7", "7"], ["8", "8"], ["9", "9"], ["×", "×"], ["e", "e"],
                        ["4", "4"], ["5", "5"], ["6", "6"], ["−", "−"], ["ans", "ans"],
                        ["1", "1"], ["2", "2"], ["3", "3"], ["+", "+"], ["=", "="],
                        ["0", "0"], [",", ","]
                    ]
                    delegate: BrunoButton {
                        required property var modelData
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.columnSpan: modelData[0] === "0" ? 2 : 1
                        Layout.rowSpan: 1
                        text: modelData[1]
                        primary: modelData[0] === "="
                        font.pixelSize: /[0-9,]/.test(modelData[0]) ? 20 : 15
                        onClicked: {
                            var k = modelData[0]
                            if (k === "C") win.clearAll()
                            else if (k === "⌫") win.backspace()
                            else if (k === "=") win.equals()
                            else if (k === "ans") { if (history.count) win.press(history.get(0).r) }
                            else win.press(k)
                        }
                    }
                }
            }
        }
    }
}
