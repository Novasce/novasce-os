.pragma library
// A regra dos avisos, num lugar só. Sem tela e sem Plasma: o tests/avisos.test.py roda este arquivo no node.

// Os programas da casa se apresentam com este nome (novasce-barra e Ajuda), ou com o arquivo .desktop deles.
function daCasa(a) { return a.programa === "Novasce OS" || /^(com\.novasce\.|org\.novasce\.|novasce-)/.test(a.entrada || "") }

// "espera": tem ação (ou tinha quando chegou), é urgente, ou é da casa e ficou na tela esperando resposta (sem prazo).
// "saber": o resto.
function grupo(a) { return a.acao || a.urgente || (daCasa(a) && a.semPrazo) ? "espera" : "saber" }

// O aviso é escrito por qualquer programa: daqui só sai texto. As marcas somem, com o endereço do link e da imagem
// dentro delas, e o que sobra a tela mostra letra por letra (Text.PlainText).
function soTexto(s, limite) {
    const nomes = { lt: "<", gt: ">", quot: "\"", apos: "'", nbsp: " ", amp: "&" }
    const t = String(s === undefined || s === null ? "" : s).slice(0, 4000)
        .replace(/<\?[^>]*\?>/g, "").replace(/<br\s*\/?>|<\/(p|tr|div)>/gi, "\n").replace(/<\/?[a-z][^>]*>/gi, "")
        .replace(/&(?:#(\d{1,7})|#x([0-9a-f]{1,6})|(lt|gt|quot|apos|nbsp|amp));/gi, (tudo, d, h, n) => {
            if (n) return nomes[n.toLowerCase()]
            const c = d ? parseInt(d, 10) : parseInt(h, 16)
            return c > 0 && c <= 0x10ffff ? String.fromCodePoint(c) : ""
        })
        // Controle e inversão de direção fazem um texto parecer outro.
        .replace(/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u200e\u200f\u202a-\u202e\u2066-\u2069]/g, "")
        .replace(/[ \t]+/g, " ").replace(/ ?\n[ \n]*/g, "\n").trim()
    const l = limite || 600, letras = Array.from(t)
    return letras.length > l ? letras.slice(0, l - 1).join("").trim() + "…" : t
}

// Só nome de ícone do tema: caminho e endereço, que o programa também pode mandar, ficam de fora.
function icone(nome) { return /^[A-Za-z0-9][A-Za-z0-9._+-]{0,127}$/.test(nome || "") && !/\.(svgz?|png|jpe?g|gif|webp)$/i.test(nome) ? nome : "" }

// 8h do dia seguinte. De meia-noite às 5h a noite ainda é a de ontem (a saudação da mesa diz "Boa noite"): 8h de hoje.
function ateAmanha(agora) { return new Date(agora.getFullYear(), agora.getMonth(), agora.getDate() + (agora.getHours() < 5 ? 0 : 1), 8, 0, 0, 0) }

function dias(d, agora) { return Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()) - new Date(agora.getFullYear(), agora.getMonth(), agora.getDate())) / 864e5) }
function dois(n) { return (n < 10 ? "0" : "") + n }
function hora(d) { return dois(d.getHours()) + ":" + dois(d.getMinutes()) }
function data(d, agora) { return dois(d.getDate()) + "/" + dois(d.getMonth() + 1) + (d.getFullYear() === agora.getFullYear() ? "" : "/" + d.getFullYear()) }

function quando(d, agora) {
    if (!d || isNaN(d.getTime())) return ""
    const min = Math.floor((agora - d) / 6e4), n = dias(d, agora)
    return min < 1 ? "agora" : min < 60 ? "há " + min + " min" : n === 0 ? hora(d) : n === -1 ? "ontem, " + hora(d) : data(d, agora)
}

// A frase do silêncio ligado, ou "" quando não há silêncio. O KDE usa um ano para "até eu desligar".
function silencio(ate, agora) {
    if (!ate || isNaN(ate.getTime()) || ate <= agora) return ""
    const n = dias(ate, agora), h = ate.getHours() + "h" + (ate.getMinutes() ? dois(ate.getMinutes()) : "")
    return n > 300 ? "Em silêncio" : "Em silêncio até " + (n === 0 ? "hoje" : n === 1 ? "amanhã" : data(ate, agora)) + ", " + h
}

// O silêncio da gaveta venceu com a mesa fechada e o som dos avisos continua mudo: o KDE só religa o som quando vê o
// silêncio acabar. `mudo` é a marca do próprio KDE de que foi ele quem calou; o som que a pessoa calou não a tem.
function somPreso(ate, daqui, mudo, agora) {
    return mudo === true && !!ate && ate <= agora && daqui !== "" && Math.floor(ate / 1000) === Math.floor(Number(daqui) / 1000)
}
