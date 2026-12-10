import QtQuick
import QtQuick.Shapes

// Vector BRUNO symbol (same geometry as branding/logo/bruno-symbol.svg).
Item {
    id: root
    property bool framed: true
    implicitWidth: 96
    implicitHeight: 96
    readonly property real s: Math.min(width, height) / 512

    Rectangle {
        visible: root.framed
        x: 16 * root.s; y: 16 * root.s
        width: 480 * root.s; height: width
        radius: 120 * root.s
        gradient: Gradient {
            GradientStop { position: 0; color: Theme.navy800 }
            GradientStop { position: 1; color: Theme.navy950 }
        }
        border.width: Math.max(1, 3 * root.s)
        border.color: Qt.rgba(46 / 255, 139 / 255, 1, 0.45)
    }
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: 40 * root.s
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            fillColor: "transparent"
            strokeColor: Theme.electric
            PathSvg { path: "M %1 %2 V %3".arg(168 * root.s).arg(128 * root.s).arg(384 * root.s) }
        }
        ShapePath {
            strokeWidth: 40 * root.s
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            fillColor: "transparent"
            strokeColor: Theme.cyan
            startX: 168 * root.s; startY: 128 * root.s
            PathLine { x: 262 * root.s; y: 128 * root.s }
            PathArc { x: 262 * root.s; y: 252 * root.s; radiusX: 62 * root.s; radiusY: 62 * root.s }
            PathLine { x: 200 * root.s; y: 252 * root.s }
        }
        ShapePath {
            strokeWidth: 40 * root.s
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            fillColor: "transparent"
            strokeColor: Theme.violet
            startX: 200 * root.s; startY: 252 * root.s
            PathLine { x: 282 * root.s; y: 252 * root.s }
            PathArc { x: 282 * root.s; y: 384 * root.s; radiusX: 66 * root.s; radiusY: 66 * root.s }
            PathLine { x: 168 * root.s; y: 384 * root.s }
        }
    }
    Rectangle {
        width: 40 * root.s; height: width; radius: width / 2
        x: 340 * root.s; y: 130 * root.s
        color: Theme.cyan
        SequentialAnimation on opacity {
            loops: Animation.Infinite
            NumberAnimation { from: 1; to: 0.35; duration: 1400; easing.type: Easing.InOutSine }
            NumberAnimation { from: 0.35; to: 1; duration: 1400; easing.type: Easing.InOutSine }
        }
    }
}
