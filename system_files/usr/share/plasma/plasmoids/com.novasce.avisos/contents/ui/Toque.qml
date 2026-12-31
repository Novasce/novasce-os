import QtQuick

// Uma palavra que se toca. Passar, apertar e escolher pelo teclado só mudam a cor.
Item {
    id: b
    property string texto: ""
    property bool escolhido: false
    property color cor: Pele.verde
    signal clicado()
    implicitWidth: rotulo.implicitWidth + 24; implicitHeight: 34
    Accessible.role: Accessible.Button
    Accessible.name: texto
    Accessible.onPressAction: clicado()
    Rectangle { anchors.fill: parent; color: Pele.verde; opacity: area.pressed ? Pele.aperta : area.containsMouse || b.escolhido ? Pele.passa : 0 }
    Rectangle { anchors.fill: parent; color: "transparent"; border { width: 1; color: Pele.verde } visible: b.escolhido }
    Letra { id: rotulo; anchors.centerIn: parent; width: Math.min(implicitWidth, b.width - 24); text: b.texto; color: b.cor; font.pixelSize: Pele.apoio + 1 }
    MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; onClicked: b.clicado() }
}
