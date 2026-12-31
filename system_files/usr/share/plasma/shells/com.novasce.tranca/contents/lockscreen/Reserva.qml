import QtQuick

// A última reserva, para quando nem a tela da casa nem a do KDE abrem. Só um campo, só com o QtQuick.
// Não é a que vem dentro do kscreenlocker: no 6.8.4 aquela perde a pergunta do sistema e não aceita nem a senha certa.
FocusScope {
    id: reserva
    focus: true
    property bool pediu: false // o sistema está esperando a senha
    property bool guardada: false // Enter antes da pergunta: a senha vai assim que ela chegar

    function manda() { pediu = false; guardada = false; authenticator.respond(campo.text) }
    function pedido(texto) { if (texto) { pediu = true; if (guardada) manda() } }

    Rectangle { anchors.fill: parent; color: "#ffffff" }
    Column {
        anchors.centerIn: parent
        spacing: 16
        width: Math.min(380, parent.width * .86)
        Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: "Trancada. Nada fechou."; color: "#060808"; font.pixelSize: 22 }
        Rectangle {
            width: parent.width; height: 48
            color: "#ffffff"; border { width: 1; color: "#00666C" }
            TextInput {
                id: campo
                anchors { fill: parent; margins: 12 }
                focus: true
                clip: true
                echoMode: TextInput.Password
                color: "#060808"
                font.pixelSize: 18
                onAccepted: {
                    if (text === "") return
                    aviso.text = "Conferindo"
                    if (reserva.pediu) reserva.manda(); else reserva.guardada = true
                }
            }
        }
        Text { id: aviso; width: parent.width; height: 24; horizontalAlignment: Text.AlignHCenter; text: "Digite a sua senha e aperte Enter."; color: "#3A4245"; font.pixelSize: 16 }
    }
    Connections {
        target: authenticator
        function onPromptForSecretChanged() { reserva.pedido(authenticator.promptForSecret) }
        function onPromptChanged() { reserva.pedido(authenticator.prompt) }
        function onFailed(tipo) {
            if (tipo != 0) return
            reserva.pediu = false
            campo.text = ""
            aviso.text = "Essa senha não abriu. Tente de novo."
            authenticator.startAuthenticating()
        }
        function onSucceeded() { Qt.quit() }
    }
    Timer { interval: 1000; repeat: true; running: true; triggeredOnStart: true; onTriggered: if (!reserva.pediu) authenticator.startAuthenticating() }
}
