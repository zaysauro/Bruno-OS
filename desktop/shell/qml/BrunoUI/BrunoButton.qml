import QtQuick
import QtQuick.Controls.Basic

Button {
    id: control
    property bool primary: false
    property bool danger: false
    implicitHeight: 40
    leftPadding: 18
    rightPadding: 18
    font.family: Theme.font
    font.pixelSize: 14
    font.weight: Font.DemiBold
    hoverEnabled: true

    contentItem: Text {
        text: control.text
        font: control.font
        color: control.enabled ? Theme.text : Theme.textDisabled
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }
    background: Rectangle {
        radius: Theme.radiusSmall
        border.width: control.primary || control.danger ? 0 : 1
        border.color: control.activeFocus ? Theme.electric : Theme.glassBorder
        gradient: control.primary ? brand : null
        color: control.danger ? Theme.danger
             : control.down ? Theme.navy600
             : control.hovered ? Theme.navy700 : Theme.navy800
        opacity: control.enabled ? (control.down ? 0.85 : 1) : 0.5
        Gradient {
            id: brand
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: control.hovered ? Theme.electricLight : Theme.electric }
            GradientStop { position: 1; color: Theme.violet }
        }
        Behavior on color { ColorAnimation { duration: Theme.animFast } }
    }
}
