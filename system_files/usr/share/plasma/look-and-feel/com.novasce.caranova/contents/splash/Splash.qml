/*
    Novasce OS: abertura da cara nova (KSplash), a tela de carregar a mesa de cada pessoa.
    Fundo branco, o cata-vento verde parado e uma linha que anda um passo por estágio do KDE.
    A linha conta o que já abriu, nunca o tempo que falta: não há número nem relógio.
    Nada gira. Com as animações do sistema desligadas, a linha pula direto.
*/
import QtQuick
import org.kde.kirigami as Kirigami

Rectangle {
    id: root
    color: "#FFFFFF"

    property int stage

    // O KSplash avisa os estágios de 1 a 6; a linha acompanha.
    readonly property real progresso: Math.max(0, Math.min(1, stage / 6))

    Kirigami.Icon {
        readonly property real lado: Math.round(root.height * 0.1)
        width: lado
        height: lado
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round(root.height * 0.45 - height / 2)
        source: "novasce-logo" // o vetor oficial em verde, do 10-marca.sh
    }

    Rectangle {
        id: trilho
        width: Math.round(root.width * 0.125)
        height: 2
        color: Qt.rgba(58 / 255, 66 / 255, 69 / 255, 0.14)
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round(root.height * 0.583)

        Rectangle {
            height: parent.height
            color: "#00666C"
            width: parent.width * root.progresso
            Behavior on width {
                enabled: Kirigami.Units.longDuration > 1
                NumberAnimation { duration: 240; easing.type: Easing.OutCubic }
            }
        }
    }

    Text {
        text: "Novasce OS"
        color: "#3A4245"
        font.family: "Inter Tight"
        font.pixelSize: Math.round(root.height * 0.02)
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Math.round(root.height * 0.061)
    }
}
