import QtQuick
import QtQuick.Window
import org.kde.layershell as LayerShell

// A gaveta dos avisos: encosta na direita, entre as duas barras. Um toque fora dela fecha.
Window {
    id: tela
    required property Avisos avisos
    property int sel: 0      // a linha escolhida pelo teclado; a última é o pé
    property int botao: 0    // o botão escolhido dentro dela
    property bool teclado: false
    readonly property var linhas: [].concat(
        avisos.espera.length ? [{ titulo: "Espera você" }] : [], avisos.espera.map(a => ({ aviso: a })),
        avisos.saber.length ? [{ titulo: "Só para saber" }] : [], avisos.saber.map(a => ({ aviso: a })))
    readonly property bool vazia: !linhas.length

    function abre() { avisos.agora = new Date(); sel = 0; botao = 0; teclado = false; visible = true; foco.forceActiveFocus(); lista.positionViewAtBeginning() }
    function fecha() { visible = false }
    function troca() { visible ? fecha() : abre() }
    function anda(passo) {
        let i = teclado ? sel + passo : 0
        while (i >= 0 && i < linhas.length && !linhas[i].aviso) i += passo || 1
        if (i < 0) return
        teclado = true; sel = Math.min(i, linhas.length); botao = 0
        if (sel < linhas.length) lista.positionViewAtIndex(sel, ListView.Contain)
    }
    function toca() {
        if (!teclado) return
        if (sel >= linhas.length) return pe.clicado()
        const a = linhas[sel]?.aviso, b = a ? avisos.botoes(a) : []
        if (a) botao < b.length ? age(a, b[botao].nome) : avisos.tira(a)
    }
    // Viu quem teve o título inteiro na tela: a ponta que aparece no pé da lista não conta.
    function confereVistos() {
        for (let i = 0; visible && i < linhas.length; i++) {
            const l = linhas[i].aviso ? lista.itemAtIndex(i) : null
            if (l && l.y + Math.min(l.height, 80) <= lista.contentY + lista.height) avisos.viu(linhas[i].aviso)
        }
    }
    // A ação costuma abrir uma janela: a gaveta sai da frente. O passe da janela nova é pedido por esta, então espera um instante.
    function age(aviso, nome) { avisos.faz(aviso, nome); saida.start() }
    onVisibleChanged: { avisos.aberta = visible; if (visible) olhar.restart() }
    onLinhasChanged: { olhar.restart(); if (sel > linhas.length) sel = linhas.length; if (teclado && sel < linhas.length && !linhas[sel].aviso) sel = Math.min(sel + 1, linhas.length) }

    color: "transparent"; flags: Qt.FramelessWindowHint; title: "Os avisos"
    LayerShell.Window.scope: "novasce-avisos"
    LayerShell.Window.layer: LayerShell.Window.LayerTop
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    LayerShell.Window.exclusionZone: 0
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityExclusive
    LayerShell.Window.wantsToBeOnActiveScreen: true

    Timer { id: olhar; interval: 300; onTriggered: tela.confereVistos() }
    Timer { id: saida; interval: 200; onTriggered: tela.fecha() }
    MouseArea { anchors.fill: parent; onClicked: tela.fecha() }
    Rectangle {
        id: folha
        anchors { right: parent.right; top: parent.top; bottom: parent.bottom }
        width: Math.min(Pele.largura, parent.width); color: Pele.branco
        MouseArea { anchors.fill: parent } // o toque dentro da gaveta não fecha
        Rectangle { width: 1; height: parent.height; color: Pele.contorno }
        Rectangle { width: parent.width; height: 1; color: Pele.contorno }

        Row {
            id: titulo
            x: Pele.margem; y: 18
            Letra { id: os; text: "Os "; font { pixelSize: Pele.titulo; letterSpacing: -.045 * Pele.titulo } }
            Letra { text: "avisos"; anchors.baseline: os.baseline; font { family: Pele.destaque; italic: true; pixelSize: Pele.titulo * 1.06; letterSpacing: -.03 * Pele.titulo } }
        }
        Toque { anchors { right: parent.right; rightMargin: 12; verticalCenter: titulo.verticalCenter } texto: "Fechar"; cor: Pele.chumbo; onClicado: tela.fecha() }

        Column {
            visible: tela.vazia
            x: Pele.margem; y: titulo.y + titulo.height + 34; width: parent.width - 2 * Pele.margem; spacing: 8
            Letra { text: "Nada espera"; font.pixelSize: 20 }
            Letra { width: parent.width; wrapMode: Text.WordWrap; text: "O que chegar aparece aqui e fica até você ver."; color: Pele.chumbo }
        }
        ListView {
            id: lista
            anchors { left: parent.left; right: parent.right; top: titulo.bottom; topMargin: 14; bottom: traco.top }
            clip: true; boundsBehavior: Flickable.StopAtBounds
            onContentYChanged: olhar.restart(); onContentHeightChanged: olhar.restart(); onCountChanged: olhar.restart()
            model: tela.visible ? tela.linhas.length : 0
            delegate: Loader {
                id: vaga
                required property int index
                readonly property var linha: tela.linhas[index] || ({})
                width: ListView.view.width
                sourceComponent: linha.aviso ? umAviso : cabeca
                Component { id: cabeca; Item { implicitHeight: 44; Letra { x: Pele.margem; anchors { bottom: parent.bottom; bottomMargin: 8 } text: vaga.linha.titulo || ""; color: Pele.chumbo; font.pixelSize: Pele.apoio; Accessible.role: Accessible.Heading } } }
                Component {
                    id: umAviso
                    Aviso {
                        aviso: vaga.linha.aviso || null; avisos: tela.avisos
                        escolhido: tela.teclado && tela.sel === vaga.index; botao: tela.botao
                        onAge: nome => tela.age(aviso, nome)
                    }
                }
            }
        }
        Rectangle { id: traco; anchors { left: parent.left; right: parent.right; bottom: pe.top } height: 1; color: Pele.contorno }
        Item {
            id: pe
            signal clicado()
            onClicado: tela.avisos.silencio ? tela.avisos.fala() : tela.avisos.cala()
            readonly property bool escolhido: tela.teclado && tela.sel >= tela.linhas.length
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: Pele.linha
            Accessible.role: Accessible.Button
            Accessible.name: tela.avisos.silencio ? tela.avisos.silencio + ". Voltar a mostrar" : "Silêncio até amanhã"
            Accessible.onPressAction: clicado()
            Rectangle { anchors.fill: parent; anchors.leftMargin: 1; color: Pele.verde; opacity: area.pressed ? Pele.aperta : area.containsMouse || pe.escolhido ? Pele.passa : 0 }
            Letra { x: Pele.margem; anchors.verticalCenter: parent.verticalCenter; text: tela.avisos.silencio || "Silêncio até amanhã"; color: tela.avisos.silencio ? Pele.preto : Pele.verde }
            Letra { visible: tela.avisos.silencio !== ""; anchors { right: parent.right; rightMargin: Pele.margem; verticalCenter: parent.verticalCenter } text: "Voltar a mostrar"; color: Pele.verde }
            MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; onClicked: pe.clicado() }
        }
        Item {
            id: foco
            focus: true
            Keys.onPressed: e => {
                if (e.key === Qt.Key_Escape) tela.fecha()
                else if (e.key === Qt.Key_Down || e.key === Qt.Key_Tab) tela.anda(1)
                else if (e.key === Qt.Key_Up || e.key === Qt.Key_Backtab) tela.anda(-1)
                else if (e.key === Qt.Key_Right || e.key === Qt.Key_Left) {
                    const a = tela.teclado ? tela.linhas[tela.sel]?.aviso : null
                    if (a) tela.botao = Math.max(0, Math.min(tela.botao + (e.key === Qt.Key_Right ? 1 : -1), tela.avisos.botoes(a).length))
                }
                else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { if (!e.isAutoRepeat) tela.toca() }
                else if (e.key === Qt.Key_Delete) { const a = tela.teclado && !e.isAutoRepeat ? tela.linhas[tela.sel]?.aviso : null; if (a) tela.avisos.tira(a) }
                else return
                e.accepted = true
            }
        }
    }
}
