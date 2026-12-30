import QtQuick
import org.kde.kwin.decoration

DecorationButton {
    id: b
    property string texto: ""
    width: medida.implicitWidth + 26; height: 36
    Rectangle { anchors.fill: parent; color: "#00666C"; opacity: b.pressed ? .14 : b.hovered ? .07 : 0; Behavior on opacity { NumberAnimation { duration: 160 } } }
    Text { id: medida; anchors.centerIn: parent; text: b.texto; font { family: "Inter Tight"; pixelSize: 15; letterSpacing: -.2 } color: b.hovered ? "#060808" : "#3A4245" }
}
