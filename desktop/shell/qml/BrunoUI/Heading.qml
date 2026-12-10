import QtQuick

Text {
    property int level: 1
    color: Theme.text
    font.family: Theme.font
    font.pixelSize: level === 1 ? 34 : level === 2 ? 24 : 18
    font.weight: level === 1 ? Font.Bold : Font.DemiBold
    wrapMode: Text.WordWrap
}
