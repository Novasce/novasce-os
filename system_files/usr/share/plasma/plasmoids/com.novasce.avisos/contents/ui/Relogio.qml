import QtQuick

// O relógio da barra de cima. O lugar do número fica guardado: ele aparecer não empurra a hora.
Item {
    id: r
    property date hora
    property int quantos: 0
    property bool aberto: false
    signal clicado()
    readonly property string dia: Qt.locale().toString(hora, "dddd, d")
    implicitWidth: selo.width + 10 + texto.implicitWidth + 24
    Accessible.role: Accessible.Button
    Accessible.name: "Os avisos" + (quantos ? ", " + quantos + (quantos === 1 ? " espera você" : " esperam você") : "") + ". " + texto.text
    Accessible.onPressAction: clicado()
    Rectangle { anchors { fill: parent; topMargin: 5; bottomMargin: 5 } color: Pele.verde; opacity: area.pressed ? Pele.aperta : area.containsMouse || r.aberto ? Pele.passa : 0 }
    Rectangle {
        id: selo
        x: 12; anchors.verticalCenter: parent.verticalCenter; width: 26; height: 22; color: Pele.verde; opacity: r.quantos ? 1 : 0
        Letra { anchors.centerIn: parent; text: r.quantos > 99 ? "99+" : r.quantos; color: Pele.branco; font { pixelSize: r.quantos > 99 ? 11 : 14; letterSpacing: 0 } }
    }
    Letra { id: texto; anchors { left: selo.right; leftMargin: 10; verticalCenter: parent.verticalCenter } text: r.dia + "  " + Qt.locale().toString(r.hora, Locale.ShortFormat).split(" ").pop() }
    MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; onClicked: r.clicado() }
}
