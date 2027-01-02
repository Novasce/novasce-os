import QtCore
import QtQuick
import QtQuick.Window
import org.kde.kirigami as Kirigami
import org.kde.layershell as LayerShell
import org.kde.milou as Milou
import org.kde.plasma.plasma5support as P5Support
import org.kde.taskmanager as TaskManager

// A busca: uma tela só. Aplicativo, ajuste, nota e ajuda vêm do motor de busca do KDE; arquivo vem de uma lista de
// nomes lida ao abrir (code/arquivos.py), porque o Aurora deixa a pasta da pessoa fora do indexador do KDE; tarefa vem
// do Tenancy (code/tarefas.py), com a conta do aplicativo. O que é da máquina não espera a rede.
Window {
    id: tela
    property int sel: 0
    property bool espera: false   // Enter antes de a busca responder: abre o primeiro quando ele chegar
    property var itens: []        // o que a máquina achou, na nossa ordem
    property var tarefas: []      // o que o Tenancy achou, sempre embaixo: chega depois e não empurra nada
    property string conta: ""     // como está a conta do Tenancy: "" enquanto não se sabe, "ok" ou o motivo
    property string arquivos: ""  // a lista de nomes; o formato está em code/arquivos.py
    readonly property string termo: campo.text.trim()
    readonly property int total: termo ? itens.length + tarefas.length : Math.min(4, atalhos.count)
    readonly property int cabem: Math.max(4, Math.floor((height - lista.y) / 58))
    readonly property int dasTarefas: cabem < 8 ? 2 : 3 // o lugar delas fica guardado
    // A pergunta à IA: desligada de fábrica, por pessoa. Sem ela, o Pergunta.qml nem se carrega.
    property bool perguntar: false
    property bool naPergunta: false // a linha dela foi escolhida pela seta; só assim o Enter pergunta
    readonly property bool quieta: !busca.querying && !relogio.running && !demora.running
    readonly property string codigo: Qt.resolvedUrl("../code/").toString().replace("file://", "")
    readonly property int corpo: Math.max(46, Math.min(width * .066, height * .108, 112))
    // Só o que a pessoa procura pelo nome. Comando de terminal, atalho de site e sair da sessão ficam de fora.
    // Os aplicativos não estão aqui: o KDE dá a eles o código exec://, igual ao do comando de terminal (veja o arruma).
    readonly property var fontes: ["krunner_systemsettings", "krunner_placesrunner", "krunner_recentdocuments", "baloosearch", "novasce-busca", "locations", "calculator", "unitconverter"]
    // Os da casa: os quatro primeiros aparecem antes de digitar, e todos se acham por este nome.
    // Uma lista de arquivos vale o primeiro que existir: o Tenancy instalado passa na frente do da web, como na linha.
    // Com o Tenancy instalado, "IA" e "Notas" são portas dele, como na linha. O Claude e o Obsidian seguem na busca, pelo nome.
    readonly property var portas: String(StandardPaths.locate(StandardPaths.GenericDataLocation, "applications/com.novasce.Tenancy.desktop")) !== "" ? [["IA", "ia"], ["Notas", "notas"]] : []
    readonly property var daCasa: [[["com.novasce.Tenancy", "novasce-tenancy"], "Tenancy", "tenancy"], ["org.kde.dolphin", "Arquivos", "arquivos"], ["com.google.Chrome", "Internet", "internet"], [["novasce-ajustes", "systemsettings"], "Ajustes", "ajustes"], ["novasce-whatsapp", "WhatsApp", "conversas"], ["novasce-claude", "Claude", "ia"], ["md.obsidian.Obsidian", portas.length ? "Obsidian" : "Notas", "notas"]]
        .map(a => [[].concat(a[0]).find(id => String(StandardPaths.locate(StandardPaths.GenericDataLocation, "applications/" + id + ".desktop")) !== "") || "", a[1], a[2], [].concat(a[0])])
        .filter(a => a[0])
    // O que ficou para trás (o Tenancy da web, com o instalado na frente) também não aparece na busca: um Tenancy só.
    // O painel completo do KDE continua se achando pelo nome dele, Configurações do Sistema.
    readonly property var reservas: daCasa.reduce((r, a) => r.concat(a[3].filter(id => id !== a[0] && id !== "systemsettings")), [])

    function abre() { campo.text = ""; sel = 0; espera = false; visible = true; campo.forceActiveFocus(); executa("arquivos.py"); executa("tarefas.py") }
    function fecha() { visible = false; perguntar = false; for (const t of [relogio, demora, vezDasTarefas, saida]) t.stop(); arquivos = ""; itens = []; tarefas = [] }
    function troca() { visible ? fecha() : abre() }
    // Roda um dos dois programas da busca. O termo vai codificado: só letra, número e %.
    function executa(nome, termo) {
        const c = "/usr/bin/python3 -I '" + decodeURIComponent(codigo).replace(/'/g, "'\\''") + nome + "'" + (termo ? " " + codifica(termo) : "")
        programas.disconnectSource(c); programas.connectSource(c)
        return c
    }
    function codifica(s) { return encodeURIComponent(s).replace(/[^A-Za-z0-9%]/g, c => "%" + c.charCodeAt(0).toString(16).toUpperCase()) }
    function roda(i) {
        if (i < 0 || i >= total || saida.running) return // já abriu e está fechando: o segundo clique não abre de novo
        if (termo && i >= itens.length) return abreEndereco(tarefas[i - itens.length].url)
        const casa = termo ? itens[i].casa : i
        if (casa >= 0) { atalhos.requestActivate(atalhos.makeModelIndex(casa)); fecha() }
        else if (itens[i].url) abreEndereco(itens[i].url)
        else if (busca.run(busca.index(itens[i].linha, 0))) fecha()
    }
    // Fechar no mesmo instante cancela a abertura: o KDE pede o passe da janela nova a esta, que já sumiu.
    function abreEndereco(url) { Qt.openUrlExternally(url); saida.start() }
    function entra() { if (naPergunta) daIa.item.pergunta(termo); else if (termo && (relogio.running || busca.querying)) espera = true; else roda(sel) }
    function noCampo() { campo.forceActiveFocus() }
    onPerguntarChanged: if (perguntar) daIa.setSource("Pergunta.qml", { tela: tela }); else { naPergunta = false; daIa.source = "" }
    // As setas, com a linha da pergunta depois da última: ela só se escolhe andando até lá.
    function anda(passo) {
        const mais = daIa.item?.oferta ? 1 : 0, n = total + mais
        if (!n) return
        const de = naPergunta ? total : total ? sel : passo > 0 ? -1 : n
        const vai = (de + passo + n) % n
        naPergunta = mais > 0 && vai === total
        sel = naPergunta ? -1 : vai
    }
    function liso(s) { return String(s).normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase() }
    function peso(nome, q) { const n = liso(nome); return n.startsWith(q) ? 0 : n.includes(" " + q) ? 1 : n.includes(q) ? 2 : 3 }

    // Os arquivos cujo nome tem todas as palavras, pelo começo de cada uma. A lista já vem do mais novo para o mais velho.
    function achaArquivos(q, quantos) {
        const marcas = q.replace(/[^a-z0-9]+/g, " ").trim().split(" ").filter(p => p).map(p => (p === "hoje" || p === "ontem" ? "\x02" : "\x01") + p).sort((a, b) => b.length - a.length)
        const r = [], tudo = arquivos
        for (let p = 0; marcas.length && r.length < quantos && (p = tudo.indexOf(marcas[0], p)) >= 0;) {
            const fim = tudo.indexOf("\n", p), l = tudo.slice(tudo.lastIndexOf("\n", p) + 1, fim).split("\t")
            if (marcas.every(m => l[0].includes(m))) r.push({ data: Number(l[1]) * 1000, pasta: l[2] === "d", caminho: l.slice(3).join("\t") })
            p = fim
        }
        return r
    }
    function caminho(url) { try { return decodeURIComponent(String(url).replace("file://", "")) } catch (e) { return "" } }
    function dia(ms) {
        const d = new Date(ms), h = new Date(), dias = Math.round((new Date(h.getFullYear(), h.getMonth(), h.getDate()) - new Date(d.getFullYear(), d.getMonth(), d.getDate())) / 864e5)
        return dias === 0 ? "hoje" : dias === 1 ? "ontem" : Qt.formatDate(d, d.getFullYear() === h.getFullYear() ? "dd/MM" : "dd/MM/yyyy")
    }
    // Onde o arquivo mora e quando mudou: é o que separa dois com o mesmo nome.
    function onde(partes, pasta, data) {
        const mae = partes.length > 3 ? partes[partes.length - 1] : ""
        return (pasta ? "Pasta" : "Arquivo") + (mae ? " em " + (mae.length > 24 ? mae.slice(0, 23) + "…" : mae) : "") + ", " + dia(data)
    }

    // Quatro grupos: aplicativo, ajuste, arquivo e o resto. O melhor de cada um sempre aparece; o que sobra de lugar
    // vai por ordem de acerto: nome que começa pelo termo, palavra que começa, termo no meio, palavra-chave.
    function arruma() {
        const q = liso(termo)
        if (!q) { itens = []; return }
        const grupos = [[], [], [], []], vistos = new Set(), notas = new Set()
        for (let i = 0; i < busca.rowCount(); i++) {
            const m = String(busca.data(busca.index(i, 0), Milou.ResultsModel.IdRole)).match(/^novasce-busca.*?nota:(.*)$/)
            if (m) notas.add("/Brain/" + m[1])
        }
        for (let i = 0; i < atalhos.count; i++) {
            const a = app(atalhos.data(atalhos.makeModelIndex(i), TaskManager.AbstractTasksModel.LauncherUrlWithoutIcon))
            if (a && liso(a[1]).startsWith(q)) grupos[0].push({ linha: -1, casa: i, id: a[0], nome: a[1], tipo: "Aplicativo", figura: figura(a[2]), peso: -1 })
            if (a && a[0] === "com.novasce.Tenancy") for (const p of portas) if (liso(p[0]).startsWith(q)) grupos[0].push({ linha: -1, casa: i, id: a[0], nome: p[0], tipo: "Tenancy", figura: figura(p[1]), peso: -1 })
        }
        for (const f of achaArquivos(q, 4 + notas.size)) {
            if ([...notas].some(n => f.caminho.endsWith(n))) continue // já aparece como nota, com o título dela
            const partes = f.caminho.split("/"), nome = partes.pop(), url = "file://" + encodeURI(f.caminho).replace(/[?#]/g, encodeURIComponent)
            vistos.add(f.caminho)
            grupos[2].push({ linha: -1, casa: -1, url: url, nome: nome, tipo: onde(partes, f.pasta, f.data), figura: figura(f.pasta ? "arquivos" : "notas"), peso: Math.min(1, peso(nome, q)) })
        }
        for (let i = 0; i < busca.rowCount(); i++) {
            const x = busca.index(i, 0), id = String(busca.data(x, Milou.ResultsModel.IdRole))
            const urls = busca.data(x, Milou.ResultsModel.UrlsRole) || []
            // O arquivo .desktop é o que separa o aplicativo do comando de terminal.
            const programa = id.startsWith("exec://") && urls.length ? (caminho(urls[0]).match(/([^/]+)\.desktop$/) || [])[1] : undefined
            if (!programa && !fontes.some(f => id.startsWith(f))) continue
            if (programa && (reservas.includes(programa) || grupos[0].some(c => c.id === programa))) continue
            if (urls.length && vistos.has(caminho(urls[0]))) continue
            const nome = String(busca.data(x, Qt.DisplayRole)).replace(/<[^>]*>/g, "")
            const g = programa ? 0 : id.startsWith("krunner_systemsettings") ? 1 : /^(krunner_recent|baloo)/.test(id) ? 2 : 3
            const nossa = id.startsWith("novasce-busca") ? "notas" : g === 1 ? "ajustes" : g === 2 ? "notas" : ""
            grupos[g].push({ linha: i, casa: -1, nome: nome, tipo: id.startsWith("novasce-busca") ? (id.includes("ajuda:") ? "Ajuda" : "Nota") : g === 1 ? "Ajuste" : g === 0 ? "Aplicativo" : String(busca.data(x, Milou.ResultsModel.CategoryRole) || ""), figura: nossa ? figura(nossa) : busca.data(x, Qt.DecorationRole), peso: peso(nome, q) })
        }
        const ordem = (a, b) => a.peso - b.peso || a.grupo - b.grupo || a.vez - b.vez, primeiros = [], resto = []
        grupos.forEach((l, g) => {
            const certo = l.some(x => x.peso < 2) // achou pelo nome: a palavra-chave só atrapalha
            l.forEach((x, n) => { x.grupo = g; x.vez = n })
            l.filter(x => !certo || x.peso < 2).sort(ordem).slice(0, [3, 4, 4, 3][g]).forEach((x, n) => (n ? resto : primeiros).push(x))
        })
        itens = primeiros.concat(resto.sort(ordem)).slice(0, cabem - dasTarefas).sort(ordem)
        if (espera && itens.length && !busca.querying) { espera = false; roda(0) }
    }
    // Uma linha só, e só quando as tarefas ficaram de fora.
    readonly property string avisoDaConta: ({
        "sem-conta": "Para achar suas tarefas aqui, entre no aplicativo do Tenancy neste computador",
        "trancado": "Suas tarefas ficaram de fora: o cofre de senhas deste computador está trancado",
        "venceu": "Suas tarefas ficaram de fora: entre de novo no aplicativo do Tenancy",
        "sem-acesso": "Sua conta do Tenancy não alcança o quadro de tarefas",
        "sem-rede": "O Tenancy não respondeu agora: suas tarefas ficaram de fora" })[conta] || ""
    function app(url) { return daCasa.find(a => String(url).includes(a[0] + ".desktop")) }
    function figura(nome) { return StandardPaths.locate(StandardPaths.GenericDataLocation, "novasce/cara-nova/icones/" + nome + ".svg") }

    color: "#ffffff"; flags: Qt.FramelessWindowHint; title: "Buscar"
    LayerShell.Window.scope: "novasce-busca"
    LayerShell.Window.layer: LayerShell.Window.LayerTop
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    LayerShell.Window.exclusionZone: -1
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityExclusive
    LayerShell.Window.wantsToBeOnActiveScreen: true

    TaskManager.TasksModel { id: atalhos; launcherList: tela.daCasa.map(a => "applications:" + a[0] + ".desktop"); launchInPlace: true; sortMode: TaskManager.TasksModel.SortManual; groupMode: TaskManager.TasksModel.GroupApplications; filterByVirtualDesktop: false }
    Timer { id: relogio; interval: 90; onTriggered: { busca.queryString = tela.termo; demora.restart() } }
    Timer { id: saida; interval: 200; onTriggered: tela.fecha() }
    Timer { id: demora; interval: 250; onTriggered: tela.arruma() } // o motor do KDE não respondeu: mostra o que já há
    Timer { id: vezDasTarefas; interval: 350; property string pergunta: ""; onTriggered: pergunta = tela.executa("tarefas.py", tela.termo) }
    P5Support.DataSource {
        id: programas
        engine: "executable"
        onNewData: (c, d) => {
            disconnectSource(c)
            if (!tela.visible) return // fechou antes de a leitura acabar: a lista não fica na memória
            const saida = String(d.stdout)
            if (c.endsWith("arquivos.py'")) { if (saida.trim()) tela.arquivos = saida; if (tela.termo && !relogio.running) tela.arruma(); return }
            let r = { estado: "sem-rede", itens: [] }
            try { r = JSON.parse(saida) } catch (e) {}
            if (c.endsWith("tarefas.py'")) { tela.conta = r.estado; tela.perguntar = r.perguntar === true }
            else if (c === vezDasTarefas.pergunta && tela.termo) { tela.conta = r.estado; tela.tarefas = r.itens.slice(0, tela.dasTarefas) }
        }
    }
    Milou.ResultsModel {
        id: busca
        limit: 30
        // Enquanto o motor ainda responde, a tela não treme a cada linha que chega: espera o fim ou o prazo.
        function mudou() { if (!querying && !relogio.running) tela.arruma() }
        onRowsInserted: mudou(); onRowsRemoved: mudou(); onRowsMoved: mudou(); onModelReset: mudou(); onDataChanged: mudou()
        onQueryingChanged: if (!querying) { demora.stop(); tela.arruma(); tela.espera = false }
    }

    component Letra: Text { font { family: "Inter Tight"; pixelSize: 16; letterSpacing: -.2 } color: "#060808"; textFormat: Text.PlainText }
    component Linha: Item {
        id: l
        property int n: -1            // -1: linha apagada, que não se escolhe
        property string nome: ""
        property string lado: ""
        property var desenho: null
        readonly property bool on: n >= 0 && tela.sel === n
        width: parent ? parent.width : 0; height: 58
        Accessible.role: Accessible.ListItem
        Accessible.name: nome
        Rectangle { anchors.fill: parent; color: "#00666C"; opacity: toque.pressed ? .14 : l.on ? .08 : 0 }
        Rectangle { width: parent.width; height: 1; color: "#3A4245"; opacity: .2 }
        Kirigami.Icon { x: 13; anchors.verticalCenter: parent.verticalCenter; width: 22; height: 22; source: l.desenho; opacity: l.n < 0 ? .45 : 1 }
        Letra { x: 56; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 56 - lado.implicitWidth - 40; elide: Text.ElideRight; text: l.nome; font.pixelSize: 19; color: l.n < 0 ? "#6B7578" : l.on ? "#00545A" : "#060808" }
        Letra { id: lado; anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter } text: l.lado; font.pixelSize: 14; color: l.n < 0 ? "#6B7578" : "#3A4245" }
        MouseArea { id: toque; enabled: l.n >= 0; anchors.fill: parent; hoverEnabled: true; onPositionChanged: tela.sel = l.n; onClicked: tela.roda(l.n) }
    }

    Botao { x: 18; y: 5; texto: "Voltar"; onClicado: tela.fecha() }

    TextInput {
        id: campo
        x: 28; y: Math.min(tela.height * .13, 112) + 8; width: tela.width - 56; clip: true; focus: true
        font { family: "Inter Tight"; pixelSize: tela.corpo; letterSpacing: -.045 * tela.corpo }
        color: "#060808"; selectionColor: "#DAEAEB"; selectedTextColor: "#060808"
        Accessible.name: "O que você procura?"
        cursorDelegate: Rectangle { width: 3; color: "#00666C"; visible: campo.cursorVisible }
        onTextChanged: { tela.sel = 0; tela.naPergunta = false; tela.espera = false; tela.tarefas = []; vezDasTarefas.pergunta = ""
            if (tela.termo.length > 2 && tela.conta !== "" && !["sem-conta", "trancado", "venceu", "sem-acesso"].includes(tela.conta)) vezDasTarefas.restart(); else vezDasTarefas.stop()
            if (tela.termo) relogio.restart(); else { relogio.stop(); demora.stop(); busca.queryString = ""; tela.itens = [] }
        }
        Keys.onPressed: e => {
            const r = daIa.item?.aberta ? daIa.item : null // com a resposta na tela, as teclas são dela
            if (e.key === Qt.Key_Escape) r ? r.esc() : tela.fecha()
            else if (e.key === Qt.Key_Down || e.key === Qt.Key_Up) { const passo = e.key === Qt.Key_Down ? 1 : -1; r ? r.rola(passo) : tela.anda(passo) }
            else if (r && (e.key === Qt.Key_Return || e.key === Qt.Key_Enter)) {} // o Enter não manda a mesma pergunta duas vezes
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) tela.entra()
            else return
            e.accepted = true
        }
        Text { visible: !campo.text; text: "O que você procura?"; font: campo.font; color: "#6B7578" }
    }
    Column {
        id: lista
        visible: !daIa.item?.aberta
        x: 28; y: Math.round(tela.height * .433); width: tela.width - 56
        Repeater {
            model: tela.termo ? null : atalhos
            Linha {
                required property int index
                required property var model
                readonly property var app: tela.app(model.LauncherUrlWithoutIcon) || ["", model.AppName, ""]
                visible: index < 4; n: index; nome: app[1]; lado: "Abrir"; desenho: app[2] ? tela.figura(app[2]) : model.decoration
            }
        }
        Repeater {
            model: tela.termo ? tela.itens : 0
            Linha { required property int index; required property var modelData; n: index; nome: modelData.nome; lado: modelData.tipo; desenho: modelData.figura }
        }
        Repeater {
            model: tela.termo ? tela.tarefas : 0
            Linha { required property int index; required property var modelData; n: tela.itens.length + index; nome: modelData.titulo; lado: modelData.situacao ? "Tarefa, " + modelData.situacao : "Tarefa"; desenho: tela.figura("tenancy") }
        }
        Linha { visible: tela.termo !== "" && !tela.total && !busca.querying && !relogio.running && !demora.running && !vezDasTarefas.running; nome: "Nada com esse nome"; desenho: "search" }
        Linha { visible: tela.termo !== "" && tela.avisoDaConta !== ""; nome: tela.avisoDaConta; desenho: tela.figura("tenancy") }
    }
    Loader { id: daIa; x: lista.x; y: lista.y; width: lista.width; height: tela.height - lista.y }
}
