// Roda o programa do KWin do "Ao lado" (main.js) com um KWin de mentira: node --test tests/ao-lado.test.js
const test = require("node:test"), assert = require("node:assert"), fs = require("node:fs"), path = require("node:path"), vm = require("node:vm")
const CODIGO = fs.readFileSync(path.join(__dirname, "../system_files/usr/share/kwin/scripts/com.novasce.aolado/contents/code/main.js"), "utf8")

function sinal() { const l = []; return { connect: f => l.push(f), disconnect: f => { const i = l.indexOf(f); if (i >= 0) l.splice(i, 1) }, emite: (...a) => l.slice().forEach(f => f(...a)), quantos: () => l.length } }
const igual = (a, b) => assert.deepStrictEqual(JSON.parse(JSON.stringify(a)), b)

function mesa(telas = [[0, 0, 1920, 1080]]) {
    const m = { agora: 0, prazos: [], ditos: [], atalhos: {}, erros: [] }
    m.telas = telas.map(([x, y, width, height], i) => ({ name: "T" + i, geometry: { x, y, width, height } }))
    // A barra de cima tem 50 e a linha, 112: é o que sobra para as janelas.
    m.area = t => ({ x: t.geometry.x, y: t.geometry.y + 50, width: t.geometry.width, height: t.geometry.height - 162 })
    const dia = { id: "1" }
    const ws = m.ws = { screens: m.telas, stackingOrder: [], activeWindow: null, currentDesktop: dia, currentActivity: "a", windowActivated: sinal(), windowRemoved: sinal(),
        clientArea: (_, w) => m.area(w.output), raiseWindow: w => { ws.stackingOrder = ws.stackingOrder.filter(x => x !== w).concat(w) } }
    // Uma janela que responde como no Wayland: o pedido vale na hora, e o tamanho lido muda um instante depois.
    m.janela = (nome, x, y, width, height, mais = {}) => {
        let g = { x, y, width, height }, pedido = g, volta = null, modo = 0, encaixe = null
        const w = Object.assign({ nome, normalWindow: true, deleted: false, minimized: false, fullScreen: false, skipTaskbar: false, resizeable: true, moveable: true, move: false, resize: false,
            desktops: [dia], activities: [], minSize: { width: 150, height: 100 }, teimosa: 0, output: m.telas[0], frameGeometryChanged: sinal() }, mais)
        const pede = n => { pedido = n; m.depois(10, () => { if (pedido !== n) return; g = { ...n, width: Math.max(n.width, w.teimosa) }; w.frameGeometryChanged.emite() }) }
        Object.defineProperties(w, {
            frameGeometry: { get: () => ({ ...g }), set: n => pede({ x: n.x, y: n.y, width: n.width, height: n.height }) },
            clientGeometry: { get: () => ({ x: g.x + 1, y: g.y + 46, width: g.width - 2, height: g.height - 47 }) },
            maximizeMode: { get: () => modo },
            tile: { get: () => encaixe, set: t => { if (t) { volta = pedido; pede(t.lugar) } else if (encaixe) pede(volta); encaixe = t } },
        })
        w.setMaximize = (v, h) => {
            const novo = (v ? 1 : 0) | (h ? 2 : 0), a = m.area(w.output)
            if (novo === modo) return
            if (!modo) volta = pedido
            modo = novo
            pede({ x: h ? a.x : volta.x, y: v ? a.y : volta.y, width: h ? a.width : volta.width, height: v ? a.height : volta.height })
        }
        w.lugar = () => { m.anda(50); return [g.x, g.y, g.width, g.height] }
        ws.stackingOrder.push(w)
        m.usa(w)
        return w
    }
    m.usa = w => { ws.raiseWindow(w); ws.activeWindow = w; ws.windowActivated.emite(w) }
    m.fecha = w => { w.deleted = true; ws.stackingOrder = ws.stackingOrder.filter(x => x !== w); ws.windowRemoved.emite(w) }
    m.depois = (ms, f) => m.prazos.push({ em: m.agora + ms, f })
    m.anda = ms => { const fim = m.agora + ms; for (;;) { m.prazos.sort((a, b) => a.em - b.em); if (!m.prazos.length || m.prazos[0].em > fim) break; const p = m.prazos.shift(); m.agora = p.em; p.f() } m.agora = fim }
    m.toca = w => { m.usa(w); m.atalhos["novasce-ao-lado"](); m.anda(2000) }
    vm.runInNewContext(CODIGO, { workspace: ws, KWin: { MaximizeArea: 2 }, callDBus: (...a) => m.ditos.push(a[a.length - 1]), registerShortcut: (n, _t, tecla, f) => { assert.strictEqual(tecla, "", "não toma tecla de ninguém"); m.atalhos[n] = f }, registerUserActionsMenu: f => m.menu = f,
        QTimer: function () { this.timeout = sinal(); this.start = () => m.depois(this.interval, () => this.timeout.emite()) } })
    return m
}

test("divide meio a meio e devolve cada uma ao lugar de antes", () => {
    const m = mesa(), a = m.janela("a", 100, 200, 800, 600), b = m.janela("b", 700, 150, 900, 500)
    m.toca(b)
    igual([a.lugar(), b.lugar()], [[0, 50, 960, 918], [960, 50, 960, 918]])
    igual(m.ws.stackingOrder.map(w => w.nome), ["a", "b"])
    m.toca(b)
    igual([a.lugar(), b.lugar(), m.ditos], [[100, 200, 800, 600], [700, 150, 900, 500], []])
    assert.strictEqual(a.frameGeometryChanged.quantos(), 0)
})

test("o par é das duas últimas usadas, e qualquer uma das duas separa", () => {
    const m = mesa(), a = m.janela("a", 0, 100, 500, 500), b = m.janela("b", 300, 100, 500, 500), c = m.janela("c", 600, 100, 500, 500)
    m.usa(a)
    m.toca(c)
    igual([a.lugar(), b.lugar(), c.lugar()], [[0, 50, 960, 918], [300, 100, 500, 500], [960, 50, 960, 918]])
    m.toca(a)
    igual([a.lugar(), c.lugar()], [[0, 100, 500, 500], [600, 100, 500, 500]])
})

test("tela cheia, cheia só na altura e encaixe do KDE voltam como estavam, com o tamanho guardado por baixo", () => {
    for (const [v, h] of [[true, true], [true, false], [false, true]]) {
        const m = mesa(), a = m.janela("a", 100, 200, 800, 600), b = m.janela("b", 700, 150, 900, 500)
        a.setMaximize(v, h)
        const cheia = a.lugar()
        m.toca(b)
        igual([a.lugar(), a.maximizeMode], [[0, 50, 960, 918], 0])
        m.toca(b)
        igual([a.lugar(), a.maximizeMode], [cheia, (v ? 1 : 0) | (h ? 2 : 0)])
        a.setMaximize(false, false)
        igual(a.lugar(), [100, 200, 800, 600])
    }
    const m = mesa(), a = m.janela("a", 100, 200, 800, 600), b = m.janela("b", 700, 150, 900, 500), direita = { lugar: { x: 960, y: 50, width: 960, height: 918 } }
    a.tile = direita
    m.toca(b)
    igual(a.lugar(), [0, 50, 960, 918])
    m.toca(b)
    igual([a.lugar(), a.tile === direita], [[960, 50, 960, 918], true])
    a.tile = null
    igual(a.lugar(), [100, 200, 800, 600])
})

test("uma janela só: nada se move e a tela diz o que falta", () => {
    const m = mesa(), a = m.janela("a", 100, 200, 800, 600)
    m.janela("guardada", 0, 0, 300, 300, { minimized: true }); m.janela("painel", 0, 0, 300, 300, { normalWindow: false }); m.janela("filme", 0, 0, 1920, 1080, { fullScreen: true }); m.janela("outra área", 0, 0, 300, 300, { desktops: [{ id: "2" }] })
    m.toca(a)
    igual([a.lugar(), m.ditos], [[100, 200, 800, 600], ["Abra outra janela nesta tela para pôr as duas lado a lado"]])
})

test("janela que não encolhe até a metade: o corte anda; sem lugar para as duas, nada se move", () => {
    const m = mesa(), a = m.janela("a", 0, 200, 1300, 600, { minSize: { width: 1200, height: 100 } }), b = m.janela("b", 700, 150, 900, 500)
    m.toca(b)
    igual([a.lugar(), b.lugar()], [[0, 50, 1202, 918], [1202, 50, 718, 918]])
    m.toca(b)
    b.minSize = { width: 800, height: 100 }
    m.toca(b)
    igual([a.lugar(), b.lugar(), m.ditos.length], [[0, 200, 1300, 600], [700, 150, 900, 500], 1])
    const n = mesa(), c = n.janela("c", 0, 200, 400, 300, { resizeable: false }), d = n.janela("d", 700, 150, 900, 500)
    n.toca(d)
    igual([c.lugar(), d.lugar(), n.ditos], [[0, 200, 400, 300], [700, 150, 900, 500], ["Estas duas janelas não cabem lado a lado nesta tela"]])
})

test("janela que não avisa o menor tamanho e desobedece: as duas voltam", () => {
    const m = mesa(), a = m.janela("a", 0, 200, 1300, 600, { teimosa: 1100 }), b = m.janela("b", 700, 150, 900, 500)
    m.toca(b)
    igual([a.lugar(), b.lugar(), m.ditos.length], [[0, 200, 1300, 600], [700, 150, 900, 500], 1])
})

test("dois monitores: cada um com o seu par, e nenhuma janela muda de monitor", () => {
    const m = mesa([[0, 0, 1920, 1080], [1920, 0, 1366, 768]]), t = m.telas
    const a = m.janela("a", 0, 100, 500, 500), b = m.janela("b", 600, 100, 500, 500), c = m.janela("c", 2000, 100, 500, 400, { output: t[1] })
    m.usa(b)
    m.toca(c)
    igual([c.lugar(), m.ditos.length], [[2000, 100, 500, 400], 1])
    const d = m.janela("d", 2300, 100, 500, 400, { output: t[1] })
    m.toca(d)
    m.toca(b)
    igual([a, b, c, d].map(w => w.lugar()), [[0, 50, 960, 918], [960, 50, 960, 918], [1920, 50, 683, 606], [2603, 50, 683, 606]])
    // O monitor sai no meio: o tamanho de antes volta, no monitor que ficou.
    m.ws.screens = [t[0]]; c.output = d.output = t[0]
    m.toca(d)
    igual([c.lugar(), a.lugar()], [[710, 309, 500, 400], [0, 50, 960, 918]])
    m.atalhos["novasce-separar"](); m.anda(100)
    igual([a.lugar(), b.lugar()], [[0, 100, 500, 500], [600, 100, 500, 500]])
})

test("fechar uma das duas devolve a outra", () => {
    const m = mesa(), a = m.janela("a", 100, 200, 800, 600), b = m.janela("b", 700, 150, 900, 500)
    a.setMaximize(true, true)
    m.toca(b)
    m.fecha(b)
    igual([a.lugar(), a.maximizeMode], [[0, 50, 1920, 918], 3])
})

test("fechar uma das duas não desarruma a que a pessoa já mexeu", () => {
    const casos = {
        "tela cheia (F11)": [w => { w.fullScreen = true; w.frameGeometry = { x: 0, y: 0, width: 1920, height: 1080 } }, [0, 0, 1920, 1080]],
        "maximizada": [w => w.setMaximize(true, true), [0, 50, 1920, 918]],
        "cheia só na altura": [w => w.setMaximize(true, false), [0, 50, 960, 918]],
        "encaixada pelo KDE": [w => w.tile = { lugar: { x: 0, y: 50, width: 960, height: 459 } }, [0, 50, 960, 459]],
        "encaixada pelo KDE na mesma metade": [w => w.tile = { lugar: { x: 0, y: 50, width: 960, height: 918 } }, [0, 50, 960, 918]],
        "arrumada à mão": [w => w.frameGeometry = { x: 40, y: 90, width: 700, height: 500 }, [40, 90, 700, 500]],
        "só levada para o lado": [w => w.frameGeometry = { x: 30, y: 50, width: 960, height: 918 }, [30, 50, 960, 918]],
    }
    for (const [nome, [mexe, fica]] of Object.entries(casos)) {
        const m = mesa(), a = m.janela("a", 100, 200, 800, 600), b = m.janela("b", 700, 150, 900, 500)
        m.toca(b)
        mexe(a)
        m.anda(50)
        const modo = a.maximizeMode, encaixe = a.tile
        m.fecha(b)
        assert.deepStrictEqual([a.lugar(), a.maximizeMode, a.tile === encaixe], [fica, modo, true], nome)
        // O par acabou: o próximo toque não tenta devolver nada.
        assert.strictEqual(m.menu(a).checked, false, nome)
    }
})

test("fechar uma das duas logo depois de dividir ainda devolve a outra", () => {
    const m = mesa(), a = m.janela("a", 100, 200, 800, 600), b = m.janela("b", 700, 150, 900, 500)
    m.usa(b); m.atalhos["novasce-ao-lado"](); m.fecha(b); m.anda(2000)
    igual(a.lugar(), [100, 200, 800, 600])
})

test("quem trocou de par e de lado conta a metade nova, e não a do par antigo", () => {
    const m = mesa(), a = m.janela("a", 0, 200, 500, 600), b = m.janela("b", 700, 150, 900, 500)
    m.toca(b)
    const c = m.janela("c", 1500, 100, 400, 400)
    m.usa(c); m.atalhos["novasce-ao-lado"](); m.anda(100); m.fecha(c); m.anda(2000)
    igual([a.lugar(), b.lugar()], [[0, 200, 500, 600], [700, 150, 900, 500]])
})

test("o corte que andou por causa da janela que não encolhe também conta como metade", () => {
    const m = mesa(), a = m.janela("a", 0, 200, 1300, 600, { minSize: { width: 1200, height: 100 } }), b = m.janela("b", 700, 150, 900, 500)
    m.toca(b)
    m.fecha(b)
    igual(a.lugar(), [0, 200, 1300, 600])
})

test("dividir com uma terceira solta a divisão de antes", () => {
    const m = mesa(), a = m.janela("a", 100, 200, 800, 600), b = m.janela("b", 700, 150, 900, 500)
    m.toca(b)
    const c = m.janela("c", 1000, 100, 400, 400)
    m.toca(c)
    igual([a.lugar(), b.lugar(), c.lugar()], [[100, 200, 800, 600], [0, 50, 960, 918], [960, 50, 960, 918]])
    m.atalhos["novasce-separar"](); m.anda(100)
    igual([b.lugar(), c.lugar()], [[700, 150, 900, 500], [1000, 100, 400, 400]])
})

test("clique duplo divide uma vez, e o menu da janela mostra se está dividida", () => {
    const m = mesa(), a = m.janela("a", 100, 200, 800, 600), b = m.janela("b", 700, 150, 900, 500)
    a.setMaximize(true, true)
    m.atalhos["novasce-ao-lado"](); m.anda(150); m.atalhos["novasce-ao-lado"](); m.anda(2000)
    igual([a.lugar(), b.lugar()], [[0, 50, 960, 918], [960, 50, 960, 918]])
    igual([m.menu(b).text, m.menu(b).checked, m.menu({ normalWindow: false })], ["Ao lado", true, null])
    m.menu(b).triggered(); m.anda(2000)
    igual([m.menu(b).checked, b.lugar()], [false, [700, 150, 900, 500]])
})
