import QtQuick
import org.kde.kirigami as Kirigami

// A frequência: acorda, passa e descansa. Descansando, nada é redesenhado.
// Quem usa: o fundo da mesa, a tela de entrar e a tranca. Os .qsb saem de cara-nova/fita.vert e fita.frag, na montagem.
Item {
    id: fita
    property real t: 40
    property real ritmo: 0
    property bool viva: false // não para: só para o novasce-cara medir
    property bool coberta: false // ninguém está vendo
    property real centro: .575 // altura da linha de descanso, em parte da tela
    property real alcance: .17 // até onde ela sobe e desce
    property real abertura: 1 // 0 é uma linha fina; 1 é a frequência aberta
    readonly property bool parada: Kirigami.Units.longDuration <= 1 // a pessoa desligou as animações do sistema
    // Placa sem recurso ou desenho sem os .qsb: fica a linha, que qualquer tela sabe desenhar.
    readonly property bool soLinha: GraphicsInfo.api === GraphicsInfo.Software || falhou
    property bool falhou: false
    readonly property var cores: [[0,102,108],[0,102,108],[6,8,8],[117,123,125]]

    function acorda() { if (!parada) { descansa.stop(); ritmo = 1; descansa.start() } else ritmo = 0 }
    function cor(fase, sentido) {
        const p = (t / 7.5 + fase) % 4, i = Math.floor(p); let k = p - i; k = k * k * (3 - 2 * k)
        const a = cores[i], b = cores[(i + 1) % 4]
        return Qt.vector4d((a[0]+(b[0]-a[0])*k)/255, (a[1]+(b[1]-a[1])*k)/255, (a[2]+(b[2]-a[2])*k)/255, sentido)
    }

    SequentialAnimation { id: descansa; PauseAnimation { duration: 4000 } NumberAnimation { target: fita; property: "ritmo"; to: 0; duration: 2500; easing.type: Easing.OutQuad } }
    FrameAnimation { running: fita.visible && !fita.coberta && !fita.soLinha && (fita.viva || fita.ritmo > 0); onTriggered: fita.t += Math.min(.1, frameTime) * (fita.viva ? 1 : fita.ritmo) }

    Rectangle { visible: fita.soLinha; width: parent.width; height: 2; y: Math.round(parent.height * fita.centro); color: "#00666c" }
    Repeater {
        model: [
            { f: Qt.vector4d(-14,150,74,0),  v: Qt.vector4d(-7,4,5,0),  p: Qt.vector4d(.98,.5,.2,0),  q: Qt.vector4d(2.639,4.211,4.282,0), s: 1 },
            { f: Qt.vector4d(6,138,80,1.4),  v: Qt.vector4d(-6,5,-4,0), p: Qt.vector4d(.95,.5,.22,0), q: Qt.vector4d(5.4,1.2,.6,0), s: -1 },
            { f: Qt.vector4d(14,128,92,2.7), v: Qt.vector4d(-8,-5,4,0), p: Qt.vector4d(.9,.55,.2,0),  q: Qt.vector4d(.75,2.9,2.2,0), s: 1 }]
        ShaderEffect {
            required property var modelData
            anchors.fill: parent
            visible: !fita.soLinha
            onStatusChanged: if (status === ShaderEffect.Error) fita.falhou = true
            mesh: GridMesh { resolution: Qt.size(240, 24) }
            property real t: fita.t
            property real larg: width
            property real alt: height
            property vector4d forma: modelData.f
            property vector4d lugar: Qt.vector4d(fita.centro, fita.alcance, .85, .8 * fita.abertura)
            property vector4d kk: Qt.vector4d(1, 1.5, 2, 62) // w: quantos fios
            property vector4d vv: modelData.v
            property vector4d pp: modelData.p
            property vector4d qq: modelData.q
            property vector4d cor: fita.cor(modelData.f.w, modelData.s)
            vertexShader: "fita.vert.qsb"
            fragmentShader: "fita.frag.qsb"
        }
    }
}
