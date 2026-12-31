import QtQuick
import QtQml.Models
import org.kde.kirigami as Kirigami
import org.kde.kscreenlocker as ScreenLocker
import org.kde.plasma.private.keyboardindicator as Tecla
import org.kde.plasma.private.sessions as Sessao
import org.kde.plasma.workspace.components as Mesa
import org.kde.plasma.workspace.keyboardlayout as Teclado
import "../../../../wallpapers/com.novasce.frequencia/contents/ui" as Casa

// A tranca da casa: a hora, a data, a frequência quase parada e o campo da senha. Só a aparência é nossa.
// Parada, a tela só se redesenha quando o minuto vira.
Item {
    id: tela
    property alias campo: campo
    property bool pronta: false // a porta confere: sem isto em 3 segundos, entra a tela do KDE
    readonly property bool serve: jeitos.count <= 1 // só senha (e o leitor de digital, que corre ao lado)
    property bool acordada: false // alguém está aqui
    readonly property bool minha: Comum.ativa === null || Comum.ativa === tela.Window.window // o monitor do teclado
    readonly property string nome: String(kscreenlocker_userName).trim().split(" ")[0]
    readonly property real um: medida.height // a altura da letra: tudo o que é texto cresce com ela
    readonly property bool caps: maiusculas.locked === true
    readonly property string fala: Comum.conferindo ? "Conferindo"
        : [Comum.aviso, caps ? "O Caps Lock está ligado." : ""].filter(x => x).join(" ")

    function acorda() {
        acordada = true
        dorme.restart()
        if (Window.active) Comum.ativa = Window.window
        if (!Comum.aberta) authenticator.startAuthenticating()
    }
    function envia() {
        if (Comum.aberta) { Qt.quit(); return } // o KDE confere de novo antes de sair
        if (Comum.conferindo || campo.text === "") return
        Comum.aviso = ""
        Comum.recado = ""
        Comum.mostra = false
        Comum.conferindo = true
        if (Comum.pediu) manda(); else { Comum.guardada = true; authenticator.startAuthenticating() }
    }
    function manda() {
        Comum.pediu = false
        Comum.guardada = false
        authenticator.respond(Comum.senha)
    }
    function limpa() { Comum.senha = ""; Comum.mostra = false; Comum.guardada = false }

    FontMetrics { id: medida; font: digitos.font }
    Tecla.KeyState { id: maiusculas; key: Qt.Key_CapsLock }
    Sessao.SessionManagement { id: sessao; onAboutToSuspend: tela.limpa() }
    Mesa.KeyboardLayoutSwitcher { id: teclado; acceptedButtons: Qt.NoButton; visible: false }

    Connections {
        target: authenticator
        function onPromptForSecretChanged() { tela.pedido(authenticator.promptForSecret) }
        function onPromptChanged() { tela.pedido(authenticator.prompt) }
        function onFailed(tipo) {
            if (tipo != 0) return // o leitor de digital, que não é a senha
            if (Comum.ativa !== null && !tela.minha) return // um monitor só responde
            const tentou = Comum.conferindo
            Comum.pediu = false
            Comum.conferindo = false
            if (tentou) {
                tela.limpa()
                Comum.aviso = Comum.recado || "Essa senha não abriu. Tente de novo."
                esquece.restart()
            }
            authenticator.startAuthenticating()
        }
        function onSucceeded() {
            authenticator.stopAuthenticating()
            if (authenticator.hadPrompt) Qt.quit()
            else { Comum.conferindo = false; Comum.aberta = true }
        }
        function onInfoMessageChanged() { tela.recado(authenticator.infoMessage) }
        function onErrorMessageChanged() { tela.recado(authenticator.errorMessage) }
    }
    function recado(texto) { if (texto) Comum.recado = Comum.aviso = texto } // o que o sistema diz, como "conta travada por 10 minutos"
    function pedido(texto) {
        if (!texto) return
        Comum.pediu = true
        Qt.callLater(mandaGuardada) // na volta seguinte do laço: a resposta dada aqui dentro sai cedo demais, e o KDE a perde
    }
    function mandaGuardada() { if (Comum.guardada && Comum.pediu) manda() }
    // Se o KDE não responder, a pessoa pode tentar de novo em vez de ficar presa em "Conferindo".
    Timer { interval: 20000; running: Comum.conferindo; onTriggered: { Comum.conferindo = false; Comum.pediu = false; Comum.guardada = false; authenticator.stopAuthenticating(); authenticator.startAuthenticating() } }
    Timer { id: esquece; interval: 6000; onTriggered: Comum.aviso = "" }
    // Sem ninguém por 10 segundos e sem nada digitado, o KDE para de esperar a senha, como na tela dele.
    Timer {
        id: dorme
        interval: 10000
        onTriggered: {
            if (Comum.senha !== "" || Comum.conferindo) { restart(); return }
            tela.acordada = false
            if (tela.minha) { Comum.pediu = false; authenticator.stopAuthenticating() }
        }
    }
    Timer { interval: 1000; repeat: true; running: tela.acordada && !authenticator.unlocked && !Comum.aberta; onTriggered: authenticator.startAuthenticating() }

    Window.onActiveChanged: if (Window.active) Comum.ativa = Window.window

    Rectangle { anchors.fill: parent; color: "#ffffff" }
    Casa.Fita {
        id: fita
        anchors.fill: parent
        centro: .53
        alcance: .13
        // Quase parada: um passo por minuto, junto com o relógio, que já redesenha a tela.
        Connections { target: relogio; function onAgoraChanged() { if (!fita.parada) fita.t += .5 } }
    }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        property real x0: -1
        cursorShape: tela.acordada ? Qt.ArrowCursor : Qt.BlankCursor
        onPositionChanged: mouse => { if (x0 >= 0) tela.acorda(); x0 = mouse.x } // o primeiro aviso é só a tela nascendo
        onPressed: { tela.acorda(); campo.forceActiveFocus() }
    }

    Casa.Relogio {
        id: relogio
        anchors.horizontalCenter: parent.horizontalCenter
        corpo: Math.min(tela.height * .2, tela.width * .24)
        y: Math.round(tela.height * .19 - height / 2)
    }

    // Embaixo da frequência: a frase, o campo e a linha de aviso, que tem lugar guardado para nada pular.
    Column {
        id: baixo
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round(Math.min(tela.height * .7, rodape.y - height - tela.um))
        spacing: Math.round(tela.um * .8)
        width: Math.min(tela.um * 19, tela.width * .86)
        opacity: tela.minha ? 1 : 0

        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            Text { id: frase; text: "Trancada. Nada "; color: "#060808"; font { family: "Inter Tight"; pixelSize: Math.round(tela.um * 1.35); letterSpacing: -.02 * tela.um } }
            Text { text: "fechou."; anchors.baseline: frase.baseline; color: "#060808"; font { family: "Instrument Serif"; italic: true; pixelSize: Math.round(tela.um * 1.5) } }
        }
        Rectangle {
            width: parent.width
            height: Math.round(tela.um * 2.5)
            color: "#ffffff"
            border { width: 1; color: campo.activeFocus ? "#00666C" : "#8B9092" }
            TextInput {
                id: campo
                anchors { left: parent.left; right: olho.left; leftMargin: tela.um * .8; rightMargin: tela.um * .5; verticalCenter: parent.verticalCenter }
                focus: true
                clip: true
                text: Comum.senha
                onTextEdited: { Comum.senha = text; Comum.aviso = "" }
                echoMode: Comum.mostra ? TextInput.Normal : TextInput.Password
                inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                color: "#060808"
                selectionColor: "#00666C"
                selectedTextColor: "#ffffff"
                font: digitos.font
                readOnly: Comum.conferindo
                Accessible.name: dica.text
                // O cursor não pisca: piscar a noite inteira é redesenhar a tela a noite inteira.
                cursorDelegate: Rectangle { width: 2; color: "#00666C"; visible: campo.activeFocus && tela.acordada }
                Keys.onPressed: event => { tela.acorda(); event.accepted = false }
                Keys.onReturnPressed: tela.envia()
                Keys.onEnterPressed: tela.envia()
                Keys.onEscapePressed: { tela.limpa(); Comum.aviso = "" } // o KDE também apaga a tela no Esc
            }
            Binding { target: campo; property: "text"; value: Comum.senha }
            Text {
                id: dica
                anchors { left: campo.left; leftMargin: 4; verticalCenter: parent.verticalCenter }
                visible: campo.text === ""
                text: Comum.aberta ? "Enter para abrir" : tela.nome ? "A senha de " + tela.nome : "A sua senha"
                textFormat: Text.PlainText
                color: "#3A4245"
                font: digitos.font
            }
            Text {
                id: olho
                anchors { right: parent.right; rightMargin: tela.um * .8; verticalCenter: parent.verticalCenter }
                width: Math.ceil(larguraDoOlho.width) // largura do texto maior: trocar a palavra não move o campo
                horizontalAlignment: Text.AlignRight
                opacity: campo.text === "" ? 0 : 1
                text: Comum.mostra ? "Esconder" : "Mostrar"
                color: "#00666C"
                font { family: "Inter Tight"; pixelSize: Math.round(tela.um * .8) }
                TextMetrics { id: larguraDoOlho; font: olho.font; text: "Esconder" }
                TapHandler { onTapped: { Comum.mostra = !Comum.mostra; campo.forceActiveFocus() } }
            }
        }
        Text {
            width: parent.width
            height: Math.round(tela.um * 2.6) // duas linhas, sempre
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            elide: Text.ElideRight
            maximumLineCount: 2
            textFormat: Text.PlainText
            color: "#060808"
            font { family: "Inter Tight"; pixelSize: Math.round(tela.um * .85) }
            text: tela.fala || (authenticator.authenticatorTypes & ScreenLocker.Authenticator.Fingerprint ? "Ou encoste o dedo no leitor." : "")
        }
    }

    component Atalho: Text {
        signal tocado()
        color: toque.hovered ? "#00666C" : "#3A4245"
        textFormat: Text.PlainText
        font { family: "Inter Tight"; pixelSize: Math.round(tela.um * .85) }
        Accessible.role: Accessible.Button
        Accessible.name: text
        HoverHandler { id: toque }
        TapHandler { onTapped: parent.tocado() }
    }
    Row {
        id: rodape
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: Math.round(tela.height * .035) }
        spacing: tela.um * 2
        opacity: tela.minha ? 1 : 0
        // Só quem tem mais de um teclado configurado: dizer qual está valendo responde à senha que "não abre".
        Atalho { visible: teclado.hasMultipleKeyboardLayouts; text: "Teclado: " + teclado.layoutNames.longName; onTocado: { teclado.keyboardLayout.switchToNextLayout(); campo.forceActiveFocus() } }
        Atalho { visible: Teclado.KWinVirtualKeyboard.available; text: "Teclado na tela"; onTocado: { campo.forceActiveFocus(); Teclado.KWinVirtualKeyboard.forceActivate() } }
        Atalho { visible: sessao.canSwitchUser; text: "Trocar de conta"; onTocado: sessao.switchUser() }
        Atalho { visible: sessao.canSuspend; text: "Suspender"; onTocado: sessao.suspend() }
    }

    // Quem usa outro jeito de entrar além da senha (cartão, rosto, chave) precisa da tela do KDE, que tem os botões.
    Instantiator { id: jeitos; model: ScreenLocker.AuthenticatorModel; delegate: QtObject {} }
    // A letra do campo segue o tamanho que a pessoa escolheu no KDE.
    Text { id: digitos; visible: false; font { family: "Inter Tight"; pointSize: Kirigami.Theme.defaultFont.pointSize * 1.15 } }

    Component.onCompleted: {
        campo.forceActiveFocus()
        fita.acorda()
        acorda()
        pronta = campo.width > 0
    }
}
