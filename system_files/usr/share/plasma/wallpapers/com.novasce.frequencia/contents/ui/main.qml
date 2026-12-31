import QtQuick
import QtQml.Models
import org.kde.coreaddons as KCoreAddons
import org.kde.plasma.plasmoid
import org.kde.taskmanager as TaskManager

// O fundo da mesa na cara nova: branco, a saudação e a frequência (Fita.qml), que acorda, passa e descansa.
WallpaperItem {
    id: raiz
    property bool coberta: false // janela em tela cheia: ninguém vê a frequência

    function confere() { let c = false; for (let i = 0; i < vigias.count; i++) c = c || vigias.objectAt(i)?.cobre === true; coberta = c }
    Component.onCompleted: { fita.acorda(); configuration.vivo = String(Date.now()); configuration.writeConfig() }

    Rectangle { anchors.fill: parent; color: "#ffffff" }
    Fita { id: fita; anchors.fill: parent; viva: raiz.configuration.modo === "viva"; coberta: raiz.coberta }

    TaskManager.TasksModel { id: janelas; groupMode: TaskManager.TasksModel.GroupDisabled; onCountChanged: volta.restart() }
    Timer { id: volta; interval: 600; onTriggered: if (janelas.count === 0) fita.acorda() } // só quando a mesa fica vazia de verdade
    Instantiator { id: vigias; model: janelas; delegate: QtObject { required property var model; readonly property bool cobre: (model.IsMaximized === true || model.IsFullScreen === true) && model.IsMinimized !== true; onCobreChanged: raiz.confere() } onObjectAdded: raiz.confere(); onObjectRemoved: Qt.callLater(raiz.confere) }

    KCoreAddons.KUser { id: pessoa }
    Row {
        id: saudacao
        property int hora: new Date().getHours()
        readonly property string nome: pessoa.fullName.trim().split(" ")[0] // conta sem nome: só a saudação
        readonly property real corpo: Math.max(46, Math.min(raiz.width * .066, raiz.height * .108, 112))
        opacity: janelas.count ? 0 : 1; Behavior on opacity { NumberAnimation { duration: 200 } }
        x: 28; y: Math.min(raiz.height * .13, 112) + 8
        Timer { interval: 60000; running: true; repeat: true; onTriggered: saudacao.hora = new Date().getHours() }
        Text { id: oi; text: (saudacao.hora < 5 || saudacao.hora >= 18 ? "Boa noite" : saudacao.hora < 12 ? "Bom dia" : "Boa tarde") + (saudacao.nome ? ", " : ""); font { family: "Inter Tight"; pixelSize: saudacao.corpo; letterSpacing: -.045 * saudacao.corpo } color: "#060808" }
        Text { text: saudacao.nome; textFormat: Text.PlainText; anchors.baseline: oi.baseline; font { family: "Instrument Serif"; italic: true; pixelSize: saudacao.corpo * 1.06; letterSpacing: -.03 * saudacao.corpo } color: "#060808" }
    }
    // Falta internet: a linha debaixo da saudação. Erro nela não tira o fundo.
    Loader { x: saudacao.x + 4; y: saudacao.y + saudacao.height + 6; opacity: saudacao.opacity; source: "SemInternet.qml" }
}
