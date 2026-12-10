import QtQuick

// Translucent surface with a hairline border — the base of every BRUNO card.
Rectangle {
    property bool highlighted: false
    color: Theme.glass
    radius: Theme.radiusMedium
    border.width: 1
    border.color: highlighted ? Theme.electric : Theme.glassBorder
    Behavior on border.color { ColorAnimation { duration: Theme.animNormal } }
}
