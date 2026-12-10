import QtQuick

// KSplash: shown while Plasma starts.
Rectangle {
    id: root
    color: "#060B1A"
    property int stage

    onStageChanged: if (stage >= 6) fade.start()

    Image {
        id: logo
        anchors.centerIn: parent
        anchors.verticalCenterOffset: -30
        source: "images/logo.png"
        sourceSize.width: 160
        sourceSize.height: 160
        SequentialAnimation on opacity {
            loops: Animation.Infinite
            NumberAnimation { from: 1; to: 0.6; duration: 1100; easing.type: Easing.InOutSine }
            NumberAnimation { from: 0.6; to: 1; duration: 1100; easing.type: Easing.InOutSine }
        }
    }
    Text {
        anchors.top: logo.bottom
        anchors.topMargin: 24
        anchors.horizontalCenter: parent.horizontalCenter
        text: "BRUNO OS"
        color: "#E8ECF8"
        font.family: "Inter"
        font.pixelSize: 26
        font.letterSpacing: 8
        font.weight: Font.Light
    }
    Rectangle {
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 90
        anchors.horizontalCenter: parent.horizontalCenter
        width: 220; height: 4; radius: 2
        color: "#1A2550"
        Rectangle {
            width: parent.width * Math.min(1, root.stage / 6)
            height: parent.height; radius: 2
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: "#38D5FF" }
                GradientStop { position: 1; color: "#8B5CF6" }
            }
            Behavior on width { NumberAnimation { duration: 300 } }
        }
    }
    OpacityAnimator { id: fade; target: root; from: 1; to: 0; duration: 400 }
}
