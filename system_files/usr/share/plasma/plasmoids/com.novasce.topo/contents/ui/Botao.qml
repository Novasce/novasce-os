import QtQuick
import org.kde.kirigami as Kirigami

// O cata-vento com uma palavra ao lado. Passar e apertar só mudam a cor do fundo.
Item {
    id: b
    property string texto: ""
    signal clicado()
    width: 160; height: 40
    Accessible.role: Accessible.Button
    Accessible.name: texto
    Accessible.onPressAction: clicado()
    Rectangle { anchors.fill: parent; color: "#00666C"; opacity: toque.pressed ? .14 : toque.containsMouse ? .07 : 0; Behavior on opacity { NumberAnimation { duration: 160 } } }
    Kirigami.Icon { x: 10; anchors.verticalCenter: parent.verticalCenter; width: 23; height: 23; source: "novasce-logo" }
    Text { x: 44; anchors.verticalCenter: parent.verticalCenter; text: b.texto; font { family: "Inter Tight"; pixelSize: 16; letterSpacing: -.2 } color: "#060808" }
    MouseArea { id: toque; anchors.fill: parent; hoverEnabled: true; onClicked: b.clicado() }
}
