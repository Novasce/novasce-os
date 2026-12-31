import QtQuick
import org.kde.plasma.clock as PlasmaClock

// A hora e a data da casa, sem sombra: na tela de entrar e na tranca. O relógio do KDE acerta sozinho depois de dormir.
Column {
    id: relogio
    property real corpo: 160
    readonly property date agora: fonte.dateTime
    readonly property string dia: Qt.locale("pt_BR").toString(agora, "dddd, d 'de' MMMM")
    spacing: Math.round(corpo * .02)

    PlasmaClock.Clock { id: fonte }
    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        text: Qt.locale("pt_BR").toString(relogio.agora, "HH:mm")
        color: "#060808"
        renderType: Text.NativeRendering // neste tamanho, o padrão do Qt deixa as curvas em quinas
        font { family: "Inter Tight"; pixelSize: relogio.corpo; letterSpacing: -.045 * relogio.corpo; features: ({ "tnum": 1 }) }
    }
    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        text: relogio.dia.charAt(0).toUpperCase() + relogio.dia.slice(1)
        color: "#3A4245"
        font { family: "Inter Tight"; pixelSize: Math.max(15, relogio.corpo * .15) }
    }
}
