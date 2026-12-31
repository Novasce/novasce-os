import QtQuick
import org.kde.kwin.decoration

// Dono: Novasce. Moldura da casa: branca, um traço em volta, o título à esquerda e as ações escritas.
Decoration {
    id: raiz
    readonly property bool cheia: decoration.client.maximized
    alpha: false
    Rectangle {
        anchors.fill: parent; color: "#ffffff"
        border { width: raiz.cheia ? 0 : 1; color: decoration.client.active ? "#a9adae" : "#d3d6d7" }
        Item {
            id: faixa
            anchors { left: parent.left; right: parent.right; top: parent.top }
            height: 46
            Text {
                anchors { left: parent.left; leftMargin: 20; right: acoes.left; rightMargin: 16; verticalCenter: parent.verticalCenter }
                text: String(decoration.client.caption).split(" \u2014 ")[0]; textFormat: Text.PlainText; elide: Text.ElideRight
                font { family: "Inter Tight"; pixelSize: 16; letterSpacing: -.2 }
                color: decoration.client.active ? "#060808" : "#3A4245"
            }
            Row {
                id: acoes
                anchors { right: parent.right; rightMargin: 7; verticalCenter: parent.verticalCenter }
                Loader { source: "AoLado.qml"; visible: status === Loader.Ready && decoration.client.maximizeable }
                Palavra { buttonType: DecorationOptions.DecorationButtonMaximizeRestore; texto: raiz.cheia ? "Janela" : "Tela cheia"; visible: decoration.client.maximizeable }
                Palavra { buttonType: DecorationOptions.DecorationButtonClose; texto: "Fechar"; visible: decoration.client.closeable }
            }
            Component.onCompleted: decoration.installTitleItem(faixa)
        }
    }
    Component.onCompleted: { borders.setBorders(1); borders.setTitle(46); maximizedBorders.setBorders(0); maximizedBorders.setTitle(46); extendedBorders.setAllBorders(5); padding.setAllBorders(0) }
}
