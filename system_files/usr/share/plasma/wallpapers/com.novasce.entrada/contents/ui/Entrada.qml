import QtQuick
import "../../../com.novasce.frequencia/contents/ui" as Casa

// A linha da tela de ligar continua daqui: no mesmo lugar e do mesmo tamanho, ela se estende e vira a frequência.
Item {
    id: entrada
    readonly property real alturaDaLinha: .583 // a mesma do novasce-cara-nova.script

    // Quando a caixa da senha aparece, o KDE desfoca o fundo e muda as cores dele. O desenho fica por cima desse filtro,
    // e no lugar dele se recolhe: clareia, para o nome e o campo lerem bem.
    readonly property bool entrando: Window.window?.blur === true

    Item {
        parent: entrada.Window.contentItem ?? entrada
        anchors.fill: parent
        z: 1
        opacity: entrada.entrando ? .3 : 1
        Behavior on opacity { NumberAnimation { duration: 800; easing.type: Easing.InOutQuad } }

        Casa.Fita { id: fita; anchors.fill: parent; centro: entrada.alturaDaLinha; abertura: 0; opacity: 0 }
        Rectangle {
            id: linha
            height: 2
            width: Math.round(entrada.width * .125)
            anchors.horizontalCenter: parent.horizontalCenter
            y: Math.round(entrada.height * entrada.alturaDaLinha)
            color: "#00666c"
        }
    }

    Casa.Relogio {
        id: relogio
        z: 2
        parent: entrada.Window.contentItem ?? entrada
        anchors.horizontalCenter: parent.horizontalCenter
        corpo: Math.min(entrada.height * .14, entrada.width * .2)
        y: Math.round(entrada.height * .16 - height / 2)
    }

    SequentialAnimation {
        id: abre
        NumberAnimation { target: linha; property: "width"; to: entrada.width; duration: 700; easing.type: Easing.InOutCubic }
        ScriptAction { script: fita.acorda() }
        ParallelAnimation {
            NumberAnimation { target: fita; property: "opacity"; to: 1; duration: 300 }
            NumberAnimation { target: linha; property: "opacity"; to: 0; duration: 500 }
            NumberAnimation { target: fita; property: "abertura"; to: 1; duration: 1600; easing.type: Easing.OutCubic }
        }
    }
    Component.onCompleted: {
        if (fita.parada) { linha.opacity = 0; fita.opacity = 1; fita.abertura = 1 } else abre.start()
    }
}
