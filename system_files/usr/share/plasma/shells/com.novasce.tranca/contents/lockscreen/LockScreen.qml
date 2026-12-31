import QtQuick

// A porta da tranca. Quem tranca, confere a senha e destranca é o KDE (kscreenlocker): nada daqui abre a máquina,
// porque ele só aceita sair depois que a senha passou. Este arquivo só escolhe qual tela aparece:
//   1. a da casa (Desenho.qml);  2. a padrão do KDE, se a da casa falhar;  3. a Reserva.qml, só com um campo.
// Só importa o QtQuick, de propósito: tudo o que pode faltar fica atrás de um Loader.
Item {
    id: porta
    // O kscreenlocker escreve nestas duas.
    property bool viewVisible: false
    property bool locked: false
    property string motivo: "" // por que saiu da tela da casa

    // Sem a chave: a cara nova está desligada. Por software: a placa caiu, e o KDE abriu de novo no modo seguro.
    readonly property bool daCasa: motivo === "" && config?.novasce === true && GraphicsInfo.api !== GraphicsInfo.Software
    readonly property string doKde: "file:///usr/share/plasma/shells/org.kde.plasma.desktop/contents/lockscreen/LockScreen.qml"

    function desiste(porque) {
        if (motivo !== "") return
        console.warn("tranca da casa: volta para a tela do KDE,", porque)
        motivo = porque
    }

    implicitWidth: 800
    implicitHeight: 600
    Rectangle { anchors.fill: parent; color: porta.daCasa ? "#ffffff" : "#060808" }

    Loader {
        id: casa
        anchors.fill: parent
        focus: porta.daCasa
        active: porta.daCasa
        source: "Desenho.qml"
        onStatusChanged: if (status === Loader.Error) porta.desiste("o desenho não abriu")
        onLoaded: if (item.serve === false) porta.desiste("há outro jeito de entrar além da senha")
    }
    Loader {
        id: padrao
        property bool reserva: false
        anchors.fill: parent
        focus: !porta.daCasa
        active: !porta.daCasa
        source: reserva ? "Reserva.qml" : porta.doKde
        onStatusChanged: {
            if (status !== Loader.Error || reserva) return
            authenticator.stopAuthenticating() // a de reserva precisa da pergunta desde o começo
            reserva = true
        }
        onLoaded: forceActiveFocus() // no Loader, e não no item: assim o teclado chega ao campo que a tela escolheu
    }
    Binding { target: padrao.item; property: "viewVisible"; value: porta.viewVisible; when: padrao.item?.viewVisible !== undefined }
    Binding { target: padrao.item; property: "locked"; value: porta.locked; when: padrao.item?.locked !== undefined }

    // Abriu, mas não ficou pronta para receber a senha, ou não tem campo à vista: a tela do KDE entra.
    Timer {
        interval: 3000
        running: porta.viewVisible && porta.daCasa
        onTriggered: if (casa.item?.pronta !== true || !(casa.item.campo?.visible && casa.item.campo.width > 0)) porta.desiste("o desenho não ficou pronto")
    }
    // A senha passou e o desenho não saiu da frente.
    Connections {
        target: authenticator
        function onSucceeded() { if (authenticator.hadPrompt) sai.start() }
    }
    Timer { id: sai; interval: 1500; onTriggered: Qt.quit() }
    // Para quem prefere, ou se algo na tela da casa não ajudar.
    Shortcut { sequence: "F8"; onActivated: porta.desiste("a pedido") }
}
