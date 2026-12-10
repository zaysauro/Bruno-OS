import QtQuick

Text {
    property bool secondary: false
    color: secondary ? Theme.textSecondary : Theme.text
    font.family: Theme.font
    font.pixelSize: 15
    lineHeight: 1.25
    wrapMode: Text.WordWrap
    textFormat: Text.PlainText
}
