import QtQuick
import org.kde.kirigami as Kirigami
import org.kde.plasma.workspace.dbus as DBus

// A pergunta à IA (docs/pedir-pela-busca.md). A Busca.qml só carrega este arquivo para quem ligou nos Ajustes.
// Escrever nunca manda nada: só o toque na linha, ou o Enter com ela escolhida pela seta. Quem fala com a IA é o
// code/perguntar.py, pelo barramento da sessão: o texto não passa por comando, arquivo nem registro.
Item {
    id: p
    required property var tela
    property bool oferta: false      // a busca não achou, ou achou pouco
    property bool aberta: false      // a resposta está no lugar da lista
    property string perguntei: ""
    property int rodada: 0           // resposta de uma pergunta que já saiu da tela não conta
    property var estado: novo()
    readonly property bool anda: aberta && estado.fim === ""
    readonly property bool deu: estado.fim === "pronta" || (estado.fim === "parada" && estado.resposta !== "")
    // O lugar da linha conta com as tarefas, que chegam depois: nada a empurra, e ela não empurra nada.
    readonly property bool semTarefas: ["sem-conta", "trancado", "venceu", "sem-acesso"].includes(contaAoAbrir)
    property string contaAoAbrir: "" // a de quando a busca abriu: a linha não anda se a conta cair no meio
    readonly property int lugar: Math.min(tela.cabem - 1, Math.max(1, tela.itens.length) + (semTarefas ? 1 : tela.dasTarefas))

    function novo() { return { vez: 0, fazendo: "Lendo a ajuda", resposta: "", fim: "", junto: "" } }
    // Só decide com a busca parada: enquanto a pessoa digita, a linha não pisca.
    function confere() { if (tela.termo.length < 3) oferta = false; else if (tela.quieta) oferta = tela.itens.length < 3; if (!oferta) tela.naPergunta = false }
    function manda(membro, argumentos, assinatura, deu, naoDeu) {
        const m = { service: "com.novasce.Pergunta", path: "/com/novasce/Pergunta", iface: "com.novasce.Pergunta", member: membro, arguments: argumentos }
        if (assinatura) m.signature = assinatura
        DBus.SessionBus.asyncCall(m, deu, naoDeu)
    }
    function pergunta(texto) {
        if (!texto || anda) return
        const r = ++rodada
        tela.naPergunta = false; perguntei = texto; estado = novo(); aberta = true; rolo.contentY = 0
        manda("Perguntar", [new DBus.string(texto)], "(s)", () => segue(r), () => caiu(r))
    }
    function segue(r) {
        if (r !== rodada || !anda) return
        manda("Seguir", [new DBus.uint32(estado.vez)], "(u)", resposta => {
            if (r !== rodada || !anda) return
            try { estado = JSON.parse(String(resposta.value)) } catch (e) { return caiu(r) }
            segue(r)
        }, () => caiu(r))
    }
    function caiu(r) { if (r === rodada && anda) estado = Object.assign({}, estado, { fim: "nao-deu", fazendo: "A pergunta não deu certo. Tente de novo" }) }
    // Para o pedido e deixa na tela o que já chegou.
    function para() {
        if (!anda) return
        rodada++
        estado = Object.assign({}, estado, { fim: "parada", fazendo: "Você parou a resposta" })
        manda("Parar", [], "", () => {}, () => {})
    }
    function sai() { para(); aberta = false }
    function esc() { if (anda) para(); else aberta = false; tela.noCampo() }
    function rola(n) { rolo.contentY = Math.max(0, Math.min(rolo.contentHeight - rolo.height, rolo.contentY + n * 90)) }
    function copia() { area.text = estado.resposta; area.selectAll(); area.copy(); area.text = ""; copiado = true; aviso.restart() }
    property bool copiado: false
    Timer { id: aviso; interval: 2000; onTriggered: p.copiado = false }
    TextEdit { id: area; visible: false; textFormat: TextEdit.PlainText }

    Component.onCompleted: contaAoAbrir = tela.conta
    Component.onDestruction: para()
    Connections {
        target: p.tela
        function onQuietaChanged() { p.confere() }
        function onItensChanged() { p.confere() }
        function onTermoChanged() { if (p.aberta && p.tela.termo !== p.perguntei) p.sai(); p.confere() }
    }

    component Letra: Text { font { family: "Inter Tight"; pixelSize: 19; letterSpacing: -.2 } color: "#060808"; textFormat: Text.PlainText; elide: Text.ElideRight }
    component Acao: Item {
        id: a
        property string texto: ""
        property bool vale: true
        signal feita()
        width: palavra.implicitWidth + 28; height: 40
        enabled: vale; opacity: vale ? 1 : .35; activeFocusOnTab: vale
        Accessible.role: Accessible.Button
        Accessible.name: texto
        Accessible.onPressAction: feita()
        Keys.onReturnPressed: e => { if (!e.isAutoRepeat) feita() }
        Keys.onEnterPressed: e => { if (!e.isAutoRepeat) feita() }
        Keys.onSpacePressed: e => { if (!e.isAutoRepeat) feita() }
        Keys.onEscapePressed: p.esc()
        Rectangle { anchors.fill: parent; color: "#00666C"; opacity: toque.pressed ? .14 : toque.containsMouse ? .07 : 0; Behavior on opacity { NumberAnimation { duration: 160 } } }
        Rectangle { anchors.fill: parent; color: "transparent"; border { width: 1; color: a.activeFocus ? "#00666C" : "#CED0D1" } }
        Letra { id: palavra; anchors.centerIn: parent; text: a.texto; font.pixelSize: 16 }
        MouseArea { id: toque; anchors.fill: parent; hoverEnabled: true; onClicked: a.feita() }
    }

    // A última linha: passar por cima não escolhe, para o Enter de sempre nunca virar pergunta sem querer.
    Item {
        visible: p.oferta && !p.aberta && p.tela.termo !== ""
        y: p.lugar * 58; width: parent.width; height: 58
        Accessible.role: Accessible.Button
        Accessible.name: "Perguntar à IA: " + p.tela.termo
        Accessible.onPressAction: p.pergunta(p.tela.termo)
        Rectangle { anchors.fill: parent; color: "#00666C"; opacity: mao.pressed ? .14 : p.tela.naPergunta || mao.containsMouse ? .08 : 0 }
        Rectangle { width: parent.width; height: 1; color: "#3A4245"; opacity: .2 }
        Kirigami.Icon { x: 13; anchors.verticalCenter: parent.verticalCenter; width: 22; height: 22; source: p.tela.figura("ia") }
        Letra { x: 56; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 56 - dica.implicitWidth - 40; text: "Perguntar à IA: " + p.tela.termo; color: p.tela.naPergunta ? "#00545A" : "#060808" }
        Letra { id: dica; anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter } text: p.tela.naPergunta ? "Enter envia ao Claude" : "Envia ao Claude"; font.pixelSize: 14; color: "#3A4245" }
        MouseArea { id: mao; anchors.fill: parent; hoverEnabled: true; onClicked: p.pergunta(p.tela.termo) }
    }

    // A resposta, no lugar da lista. Cada parte tem o seu lugar do começo ao fim: só o texto cresce, e rola.
    Item {
        visible: p.aberta
        anchors.fill: parent
        Rectangle { width: parent.width; height: 1; color: "#3A4245"; opacity: .2 }
        Kirigami.Icon {
            x: 13; y: 18; width: 22; height: 22; source: "novasce-logo"
            SequentialAnimation on opacity { running: p.anda && p.visible; loops: Animation.Infinite; alwaysRunToEnd: true; NumberAnimation { to: .3; duration: 900; easing.type: Easing.InOutSine } NumberAnimation { to: 1; duration: 900; easing.type: Easing.InOutSine } }
        }
        Letra { x: 56; width: parent.width - 56 - lado.width - 40; height: 58; verticalAlignment: Text.AlignVCenter; text: p.estado.fazendo; color: "#3A4245"; Accessible.role: Accessible.StaticText; Accessible.name: text }
        Letra { id: lado; anchors { right: parent.right; rightMargin: 12 } height: 58; verticalAlignment: Text.AlignVCenter; text: p.anda ? "Esc interrompe" : "Esc volta"; font.pixelSize: 14; color: "#3A4245" }
        Flickable {
            id: rolo
            x: 56; y: 66; width: Math.min(parent.width - 112, 980); height: pe.y - y - 14; clip: true
            contentHeight: resposta.implicitHeight; boundsBehavior: Flickable.StopAtBounds
            Letra { id: resposta; width: rolo.width; elide: Text.ElideNone; wrapMode: Text.Wrap; lineHeight: 1.3; text: p.estado.resposta; font.pixelSize: 24; font.letterSpacing: -.4; Accessible.role: Accessible.StaticText; Accessible.name: text }
        }
        Rectangle { visible: rolo.contentHeight > rolo.height; x: rolo.x + rolo.width + 12; width: 2; color: "#3A4245"; opacity: .3; height: rolo.height * rolo.height / Math.max(1, rolo.contentHeight); y: rolo.y + rolo.contentY * rolo.height / Math.max(1, rolo.contentHeight) }
        Row {
            id: pe
            x: 56; y: parent.height - 62; spacing: 10
            Acao { texto: p.copiado ? "Copiado" : "Copiar"; width: 104; vale: p.deu; onFeita: p.copia() }
            Acao { texto: "Perguntar de novo"; vale: p.aberta && !p.anda; onFeita: { p.pergunta(p.perguntei); p.tela.noCampo() } }
        }
        Letra { anchors { left: pe.right; leftMargin: 20; right: parent.right; rightMargin: 12 } y: pe.y; height: 40; verticalAlignment: Text.AlignVCenter; text: p.estado.junto; font.pixelSize: 14; color: "#3A4245" }
    }
}
