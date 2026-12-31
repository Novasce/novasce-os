import QtQuick
import org.kde.kirigami as Kirigami
import "../code/regra.js" as Regra

// Um aviso na gaveta: quem mandou e quando, o título, o texto e os botões dele, com "Tirar" sempre no fim.
Item {
    id: um
    property var aviso: null
    required property Avisos avisos
    property bool escolhido: false
    property int botao: 0
    signal age(string nome)
    readonly property var dado: aviso?.model ?? null
    readonly property var botoes: aviso ? avisos.botoes(aviso) : []
    readonly property string titulo: Regra.soTexto(dado?.summary, 160)
    readonly property string texto: Regra.soTexto(dado?.body)
    implicitHeight: coluna.height + 28
    Accessible.role: Accessible.ListItem
    Accessible.name: titulo + (texto ? ". " + texto : "")

    Rectangle { anchors.fill: parent; anchors.leftMargin: 1; color: Pele.verde; opacity: um.escolhido ? Pele.escolhe : 0 }
    Rectangle { x: Pele.margem; width: parent.width - 2 * Pele.margem; height: 1; color: Pele.chumbo; opacity: .2 }
    Column {
        id: coluna
        x: Pele.margem; y: 14; width: parent.width - 2 * Pele.margem; spacing: 5
        Item {
            width: parent.width; height: 20
            Kirigami.Icon { width: 18; height: 18; anchors.verticalCenter: parent.verticalCenter; source: Regra.icone(um.dado?.applicationIconName) || Regra.icone(um.dado?.iconName) || "novasce-logo"; fallback: "novasce-logo" }
            Letra { x: 28; width: parent.width - 28 - hora.width - 12; anchors.verticalCenter: parent.verticalCenter; text: Regra.soTexto(um.aviso?.programa, 60).replace(/\n/g, " "); color: Pele.chumbo; font.pixelSize: Pele.apoio }
            Letra { id: hora; anchors { right: parent.right; verticalCenter: parent.verticalCenter } text: um.aviso ? Regra.quando(um.aviso.mudou, um.avisos.agora) : ""; color: Pele.chumbo; font.pixelSize: Pele.apoio }
        }
        Letra { visible: text !== ""; width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 3; text: um.titulo; font.pixelSize: 18 }
        Letra { visible: text !== ""; width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 8; text: um.texto; color: Pele.chumbo; lineHeight: 1.15 }
        Flow {
            x: -12; width: parent.width + 12; topPadding: 2
            Repeater {
                model: um.botoes
                Toque { required property int index; required property var modelData; texto: modelData.rotulo; escolhido: um.escolhido && um.botao === index; onClicado: um.age(modelData.nome) }
            }
            Toque { texto: "Tirar"; cor: Pele.chumbo; escolhido: um.escolhido && um.botao >= um.botoes.length; onClicado: um.avisos.tira(um.aviso) }
        }
    }
}
