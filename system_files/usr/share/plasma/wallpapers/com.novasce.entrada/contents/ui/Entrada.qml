import QtQuick
import "../../../com.novasce.frequencia/contents/ui" as Casa

// A linha da tela de ligar continua daqui: no mesmo lugar e do mesmo tamanho, ela se estende e vira a frequência.
Item {
    id: entrada
    readonly property real alturaDaLinha: .583 // a mesma do novasce-cara-nova.script

    Casa.Fita { id: fita; anchors.fill: parent; centro: entrada.alturaDaLinha; abertura: 0; opacity: 0 }
    Rectangle {
        id: linha
        height: 2
        width: Math.round(entrada.width * .125)
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round(entrada.height * entrada.alturaDaLinha)
        color: "#00666c"
    }

    // Por cima do desfoque que o KDE põe no fundo: a hora fica sempre nítida.
    Casa.Relogio {
        id: relogio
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
