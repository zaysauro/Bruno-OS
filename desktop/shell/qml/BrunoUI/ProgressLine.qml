import QtQuick

// Thin gradient progress bar. value < 0 → indeterminate.
Rectangle {
    id: root
    property real value: 0
    implicitHeight: 6
    radius: height / 2
    color: Theme.navy700
    clip: true
    Rectangle {
        id: fill
        height: parent.height
        radius: parent.radius
        width: root.value < 0 ? parent.width * 0.3 : parent.width * Math.max(0, Math.min(1, root.value))
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: Theme.cyan }
            GradientStop { position: 1; color: Theme.violet }
        }
        Behavior on width { enabled: root.value >= 0; NumberAnimation { duration: Theme.animNormal } }
        NumberAnimation on x {
            running: root.value < 0
            loops: Animation.Infinite
            from: -fill.width; to: root.width; duration: 1200
        }
    }
}
