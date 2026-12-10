pragma Singleton
import QtQuick

// BRUNO OS design tokens. Keep in sync with branding/palette.json.
QtObject {
    readonly property color navy950: "#060B1A"
    readonly property color navy900: "#0A1128"
    readonly property color navy800: "#111A3A"
    readonly property color navy700: "#1A2550"
    readonly property color navy600: "#26336A"
    readonly property color electric: "#2E8BFF"
    readonly property color electricLight: "#5AA4FF"
    readonly property color cyan: "#38D5FF"
    readonly property color violet: "#8B5CF6"
    readonly property color violetLight: "#A78BFA"
    readonly property color text: "#E8ECF8"
    readonly property color textSecondary: "#8E9AC0"
    readonly property color textDisabled: "#56608A"
    readonly property color success: "#34D399"
    readonly property color warning: "#FBBF24"
    readonly property color danger: "#F87171"

    readonly property color glass: Qt.rgba(17 / 255, 26 / 255, 58 / 255, 0.62)
    readonly property color glassBorder: Qt.rgba(1, 1, 1, 0.08)
    readonly property color hover: Qt.rgba(1, 1, 1, 0.06)

    readonly property string font: "Inter"
    readonly property string mono: "JetBrains Mono"
    readonly property int radiusSmall: 8
    readonly property int radiusMedium: 14
    readonly property int radiusLarge: 22
    readonly property int spacing: 12
    readonly property int animFast: 120
    readonly property int animNormal: 220
}
