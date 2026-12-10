import QtQuick

Rectangle {
    property alias text: label.text
    property color tone: Theme.electric
    implicitWidth: label.implicitWidth + 16
    implicitHeight: 22
    radius: 11
    color: Qt.rgba(tone.r, tone.g, tone.b, 0.16)
    border.width: 1
    border.color: Qt.rgba(tone.r, tone.g, tone.b, 0.5)
    Text {
        id: label
        anchors.centerIn: parent
        color: parent.tone
        font.family: Theme.font
        font.pixelSize: 11
        font.weight: Font.DemiBold
    }
}
