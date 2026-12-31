.pragma library

// O que a mesa diz quando falta internet. O estado vem do serviço novasce-internet, que ouve o sistema e guarda a
// hora da queda. As janelas da casa dizem o mesmo por ui/src/internet.ts.
function le(texto) {
    try { const e = JSON.parse(String(texto)); return typeof e.tem === "boolean" ? e : { tem: true } }
    catch (erro) { return { tem: true } } // sem o serviço ninguém sabe, e a mesa não inventa uma falta
}

function dois(n) { return (n < 10 ? "0" : "") + n }
function quando(segundos, agora) {
    const d = new Date(segundos * 1000), h = new Date(agora)
    const hora = dois(d.getHours()) + ":" + dois(d.getMinutes())
    const dias = Math.round((new Date(h.getFullYear(), h.getMonth(), h.getDate()) - new Date(d.getFullYear(), d.getMonth(), d.getDate())) / 864e5)
    return (dias <= 0 ? "" : dias === 1 ? "ontem, " : dois(d.getDate()) + "/" + dois(d.getMonth() + 1) + ", ") + hora
}

function resumo(e, agora) {
    if (e.tem !== false) return ""
    const desde = typeof e.desde !== "number" ? "" : " desde " + (e.desdeQueLigou ? "que o computador ligou, " : "") + quando(e.desde, agora)
    const motivo = e.porque === "wifi-desligado" ? ": o Wi-Fi está desligado" : ""
    return "Sem internet" + desde + motivo + ". " + (e.porque === "pagina" ? "A rede pede que você entre numa página." : "As notas e os arquivos continuam aqui.")
}
