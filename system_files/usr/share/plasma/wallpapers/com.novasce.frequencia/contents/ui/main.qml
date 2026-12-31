import QtQuick
import QtQml.Models
import org.kde.coreaddons as KCoreAddons
import org.kde.kirigami as Kirigami
import org.kde.plasma.plasmoid
import org.kde.taskmanager as TaskManager

// O fundo da cara nova: branco, a saudação e a frequência, que acorda, passa e descansa.
// Descansando, nada é redesenhado. Os .qsb saem de cara-nova/fita.vert e fita.frag, na montagem.
WallpaperItem {
    id: raiz
    property real t: 40
    property real ritmo: 1
    property bool coberta: false // janela em tela cheia: ninguém vê a frequência
    readonly property bool viva: configuration.modo === "viva"
    readonly property bool parada: Kirigami.Units.longDuration <= 1 // a pessoa desligou as animações do sistema
    readonly property var cores: [[0,102,108],[0,102,108],[6,8,8],[117,123,125]]

    function acorda() { if (!parada) { descansa.stop(); ritmo = 1; descansa.start() } else ritmo = 0 }
    function confere() { let c = false; for (let i = 0; i < vigias.count; i++) c = c || vigias.objectAt(i)?.cobre === true; coberta = c }
    function cor(fase, sentido) {
        const p = (t / 7.5 + fase) % 4, i = Math.floor(p); let k = p - i; k = k * k * (3 - 2 * k)
        const a = cores[i], b = cores[(i + 1) % 4]
        return Qt.vector4d((a[0]+(b[0]-a[0])*k)/255, (a[1]+(b[1]-a[1])*k)/255, (a[2]+(b[2]-a[2])*k)/255, sentido)
    }
    Component.onCompleted: { acorda(); configuration.vivo = String(Date.now()); configuration.writeConfig() }

    SequentialAnimation { id: descansa; PauseAnimation { duration: 4000 } NumberAnimation { target: raiz; property: "ritmo"; to: 0; duration: 2500; easing.type: Easing.OutQuad } }
    FrameAnimation { running: raiz.visible && !raiz.coberta && (raiz.viva || raiz.ritmo > 0); onTriggered: raiz.t += Math.min(.1, frameTime) * (raiz.viva ? 1 : raiz.ritmo) }

    Rectangle { anchors.fill: parent; color: "#ffffff" }
    Repeater {
        model: [
            { f: Qt.vector4d(-14,150,74,0),  v: Qt.vector4d(-7,4,5,0),  p: Qt.vector4d(.98,.5,.2,0),  q: Qt.vector4d(2.639,4.211,4.282,0), s: 1 },
            { f: Qt.vector4d(6,138,80,1.4),  v: Qt.vector4d(-6,5,-4,0), p: Qt.vector4d(.95,.5,.22,0), q: Qt.vector4d(5.4,1.2,.6,0), s: -1 },
            { f: Qt.vector4d(14,128,92,2.7), v: Qt.vector4d(-8,-5,4,0), p: Qt.vector4d(.9,.55,.2,0),  q: Qt.vector4d(.75,2.9,2.2,0), s: 1 }]
        ShaderEffect {
            required property var modelData
            anchors.fill: parent
            mesh: GridMesh { resolution: Qt.size(240, 24) }
            property real t: raiz.t
            property real larg: width
            property real alt: height
            property vector4d forma: modelData.f
            property vector4d lugar: Qt.vector4d(.575, .17, .85, .8)
            property vector4d kk: Qt.vector4d(1, 1.5, 2, 62) // w: quantos fios
            property vector4d vv: modelData.v
            property vector4d pp: modelData.p
            property vector4d qq: modelData.q
            property vector4d cor: raiz.cor(modelData.f.w, modelData.s)
            vertexShader: "fita.vert.qsb"
            fragmentShader: "fita.frag.qsb"
        }
    }

    TaskManager.TasksModel { id: janelas; groupMode: TaskManager.TasksModel.GroupDisabled; onCountChanged: volta.restart() }
    Timer { id: volta; interval: 600; onTriggered: if (janelas.count === 0) raiz.acorda() } // só quando a mesa fica vazia de verdade
    Instantiator { id: vigias; model: janelas; delegate: QtObject { required property var model; readonly property bool cobre: (model.IsMaximized === true || model.IsFullScreen === true) && model.IsMinimized !== true; onCobreChanged: raiz.confere() } onObjectAdded: raiz.confere(); onObjectRemoved: Qt.callLater(raiz.confere) }

    // Na tela de entrar: o cartão com o QR vem pronto, do tamanho da tela, e só se põe por cima.
    Image { anchors.fill: parent; source: configuration.cartao || ""; fillMode: Image.PreserveAspectCrop; asynchronous: true; smooth: true }

    KCoreAddons.KUser { id: pessoa }
    Row {
        id: saudacao
        property int hora: new Date().getHours()
        readonly property string nome: pessoa.fullName.trim().split(" ")[0] // conta sem nome: só a saudação
        readonly property real corpo: Math.max(46, Math.min(raiz.width * .066, raiz.height * .108, 112))
        visible: configuration.saudacao !== false
        opacity: janelas.count ? 0 : 1; Behavior on opacity { NumberAnimation { duration: 200 } }
        x: 28; y: Math.min(raiz.height * .13, 112) + 8
        Timer { interval: 60000; running: true; repeat: true; onTriggered: saudacao.hora = new Date().getHours() }
        Text { id: oi; text: (saudacao.hora < 5 || saudacao.hora >= 18 ? "Boa noite" : saudacao.hora < 12 ? "Bom dia" : "Boa tarde") + (saudacao.nome ? ", " : ""); font { family: "Inter Tight"; pixelSize: saudacao.corpo; letterSpacing: -.045 * saudacao.corpo } color: "#060808" }
        Text { text: saudacao.nome; textFormat: Text.PlainText; anchors.baseline: oi.baseline; font { family: "Instrument Serif"; italic: true; pixelSize: saudacao.corpo * 1.06; letterSpacing: -.03 * saudacao.corpo } color: "#060808" }
    }
}
