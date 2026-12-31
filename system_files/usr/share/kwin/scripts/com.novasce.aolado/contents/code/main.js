// "Ao lado": as duas últimas janelas da mesma tela, meio a meio. Outro toque devolve cada uma ao tamanho e ao lugar de
// antes, inclusive tela cheia. Quem chama é a moldura (AoLado.qml), o menu da janela e o novasce-cara, ao desligar.
// O tests/ao-lado.test.js roda este arquivo no node, com um KWin de mentira.
const SEM_PAR = "Abra outra janela nesta tela para pôr as duas lado a lado"
const NAO_CABE = "Estas duas janelas não cabem lado a lado nesta tela"

let recentes = []      // da última usada à mais antiga
let pares = []         // [{ w, x, y, largura, altura, modo, encaixe }, a outra]
let ocupado = false    // uma divisão por vez: o segundo toque de um clique duplo não conta

function depois(ms, f) { const t = new QTimer(); t.interval = ms; t.singleShot = true; t.timeout.connect(f); t.start(); return t }
function diz(texto) { callDBus("org.kde.plasmashell", "/org/kde/osdService", "org.kde.osdService", "showText", "window", texto) }
function parDe(w) { return pares.find(p => p.some(l => l.w === w)) }
function usou(w) { if (w) recentes = [w].concat(recentes.filter(x => x !== w)) }

// Janela de verdade, à vista, na mesma tela e na mesma área de trabalho. A de outra tela não vem: cada tela tem o seu par.
function aVista(w, ref) {
    return w.normalWindow && !w.deleted && !w.minimized && !w.fullScreen && !w.skipTaskbar && w.output === ref.output
        && (!w.desktops.length || w.desktops.indexOf(workspace.currentDesktop) >= 0)
        && (!w.activities.length || w.activities.indexOf(workspace.currentActivity) >= 0)
}
function outra(w) {
    const pilha = workspace.stackingOrder.slice().reverse() // para a que abriu antes deste programa e nunca foi usada
    return recentes.concat(pilha).find(x => x !== w && aVista(x, w))
}
// O menor tamanho que a janela aceita, com a moldura.
function minimo(w) {
    return { largura: w.minSize.width + w.frameGeometry.width - w.clientGeometry.width, altura: w.minSize.height + w.frameGeometry.height - w.clientGeometry.height }
}
// Onde fica o corte: no meio, ou onde a que não aceita encolher tanto deixar. Sem lugar para as duas, -1.
function corte(area, e, d) {
    const a = minimo(e), b = minimo(d)
    if (!e.resizeable || !d.resizeable || !e.moveable || !d.moveable || Math.max(a.altura, b.altura) > area.height || a.largura + b.largura > area.width) return -1
    return Math.round(Math.max(a.largura, Math.min(area.width - b.largura, area.width / 2)))
}

// Tira a janela da tela cheia ou do encaixe do KDE, e só então lê o tamanho de antes: enquanto ela está cheia, o KWin não o conta.
function mede(w, pronto) {
    const l = { w: w, modo: w.maximizeMode, encaixe: w.tile || null }
    const anota = () => { const g = w.frameGeometry; l.x = g.x; l.y = g.y; l.largura = g.width; l.altura = g.height; pronto(l) }
    if (!l.modo && !l.encaixe) return anota()
    let feito = false
    const chega = () => { if (feito) return; feito = true; w.frameGeometryChanged.disconnect(chega); anota() }
    w.frameGeometryChanged.connect(chega)
    depois(400, chega) // programa que demora a responder
    if (l.encaixe) w.tile = null
    if (l.modo) w.setMaximize(false, false)
}
// Um lugar que ainda existe: se a tela de antes foi desligada, a janela fica onde o KWin a pôs, com o tamanho de antes.
function lugar(l) {
    const cx = l.x + l.largura / 2, cy = l.y + l.altura / 2
    const existe = workspace.screens.some(s => cx >= s.geometry.x && cx < s.geometry.x + s.geometry.width && cy >= s.geometry.y && cy < s.geometry.y + s.geometry.height)
    if (existe) return { x: l.x, y: l.y, width: l.largura, height: l.altura }
    const a = workspace.clientArea(KWin.MaximizeArea, l.w), larg = Math.min(l.largura, a.width), alt = Math.min(l.altura, a.height)
    return { x: Math.round(a.x + (a.width - larg) / 2), y: Math.round(a.y + (a.height - alt) / 2), width: larg, height: alt }
}
function devolve(l) {
    const w = l.w
    if (!w || w.deleted) return
    if (w.maximizeMode) w.setMaximize(false, false)
    w.frameGeometry = lugar(l)
    if (l.encaixe) w.tile = l.encaixe
    if (l.modo) w.setMaximize((l.modo & 1) !== 0, (l.modo & 2) !== 0) // 1: na altura. 2: na largura
}
// A pessoa ainda não mexeu nela: está na metade onde ficou. Antes de assentar (`ficou` vazio), o tamanho lido ainda é o velho.
function naMetade(l) {
    const w = l.w, f = l.ficou, g = w.frameGeometry
    if (w.fullScreen || w.maximizeMode || w.tile || w.move || w.resize) return false
    return !f || [g.x - f.x, g.y - f.y, g.width - f.width, g.height - f.height].every(d => Math.abs(d) <= 2)
}
function separa(p) { pares = pares.filter(x => x !== p); p.forEach(devolve) }
function separaTudo() { pares.slice().forEach(separa) }

function divide(w, o) {
    const area = workspace.clientArea(KWin.MaximizeArea, w)
    if (corte(area, w, o) < 0) return diz(NAO_CABE)
    ocupado = true
    // A outra já estava dividida com uma terceira: essa divisão acaba, a terceira volta, e vale o lugar que já se sabia
    // da outra. Medir de novo daria a metade da tela, porque o KWin leva um instante para mudar o tamanho.
    const dela = parDe(o), sabido = dela ? dela.find(l => l.w === o) : null
    if (dela) { pares = pares.filter(x => x !== dela); dela.filter(l => l.w !== o).forEach(devolve) }
    depois(1500, () => ocupado = false) // se algo falhar no meio, o botão não fica surdo
    mede(w, a => (sabido ? f => f(sabido) : f => mede(o, f))(b => {
        // Quem estava mais à esquerda fica à esquerda; empatadas, a que a pessoa tocou.
        const par = b.x + b.largura / 2 < a.x + a.largura / 2 ? [b, a] : [a, b]
        const c = corte(area, par[0].w, par[1].w)
        par.forEach(l => l.ficou = null)
        pares.push(par)
        if (c < 0 || a.w.deleted || b.w.deleted) { separa(par); ocupado = false; return diz(NAO_CABE) }
        const alvo = [{ x: area.x, y: area.y, width: c, height: area.height }, { x: area.x + c, y: area.y, width: area.width - c, height: area.height }]
        par.forEach((l, i) => { if (l.w.maximizeMode) l.w.setMaximize(false, false); l.w.frameGeometry = alvo[i] })
        workspace.raiseWindow(o)
        workspace.raiseWindow(w)
        // Há programa que não avisa o menor tamanho e desobedece: aí nada fica pela metade.
        depois(700, () => {
            ocupado = false
            // Lido, e não o pedido: o terminal arredonda o tamanho para caber letras inteiras.
            par.forEach((l, i) => {
                if (l.w.deleted) return
                const mexeu = l.w.move || l.w.resize || l.w.maximizeMode || l.w.fullScreen, g = mexeu ? alvo[i] : l.w.frameGeometry
                l.ficou = { x: g.x, y: g.y, width: g.width, height: g.height }
            })
            if (pares.indexOf(par) < 0 || !par.some((l, i) => l.w.frameGeometry.width > alvo[i].width + 2)) return
            if (par.some(l => l.w.move || l.w.resize || l.w.maximizeMode)) return // a pessoa já está mexendo
            separa(par)
            diz(NAO_CABE)
        })
    }))
}

function aoLado(w) {
    if (!w || ocupado) return
    const p = parDe(w)
    if (p) { ocupado = true; depois(400, () => ocupado = false); return separa(p) }
    if (!w.normalWindow || w.fullScreen) return
    const o = outra(w)
    if (!o) return diz(SEM_PAR)
    divide(w, o)
}

usou(workspace.activeWindow)
workspace.windowActivated.connect(usou)
workspace.windowRemoved.connect(w => {
    recentes = recentes.filter(x => x !== w)
    const p = parDe(w)
    if (!p) return
    pares = pares.filter(x => x !== p)
    p.filter(l => l.w !== w && naMetade(l)).forEach(devolve) // ficou uma só: volta ao tamanho de antes, se a pessoa não mexeu nela
})
registerShortcut("novasce-ao-lado", "Ao lado: as duas últimas janelas meio a meio", "", () => aoLado(workspace.activeWindow))
registerShortcut("novasce-separar", "Ao lado: devolver todas as janelas ao lugar de antes", "", separaTudo)
// No menu da janela (botão direito na moldura, ou Alt + F3): serve também às que desenham a própria moldura.
registerUserActionsMenu(w => w.normalWindow ? { text: "Ao lado", checkable: true, checked: parDe(w) !== undefined, triggered: () => aoLado(w) } : null)
