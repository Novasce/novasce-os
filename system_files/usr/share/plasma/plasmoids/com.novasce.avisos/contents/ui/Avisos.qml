import QtQuick
import org.kde.notificationmanager as NM
import org.kde.taskmanager as TaskManager
import "../code/regra.js" as Regra

// O que funciona, sem tela: a lista vem do servidor de avisos do próprio Plasma, no mesmo processo. Nada aqui lê
// arquivo nem usa a rede, e nada vai para o disco além do não perturbe, que é do Plasma.
QtObject {
    id: raiz
    property date agora: new Date()     // o relógio põe a hora aqui, a cada minuto
    property bool aberta: false         // a gaveta está na tela
    property string silencioDaqui: ""   // até quando vai o silêncio ligado pela gaveta; o main.qml guarda
    property var espera: []             // "Espera você" e "Só para saber", do mais novo ao mais velho
    property var saber: []
    readonly property string silencio: Regra.silencio(ajustes.notificationsInhibitedUntil, agora)

    property var teveAcao: ({})  // o aviso que vence perde os botões; ainda espera a pessoa
    property var vistos: ({})    // apareceu na gaveta aberta
    property var guardados: ({}) // "Só para saber" já visto: sai daqui e continua no histórico do KDE

    // A pessoa viu: marca também no Plasma, para o sino dele não contar de novo.
    function viu(aviso) { if (!aviso || vistos[aviso.chave]) return; vistos[aviso.chave] = true; aviso.model.read = true }
    // Com a gaveta aberta o aviso aparece nela, e não por cima dela: sai da tela sem perder os botões.
    function recolhe() { for (let i = 0; i < vigias.count; i++) { const a = vigias.objectAt(i); if (a && !a.model.expired) a.model.expired = true } }
    // Ao fechar a gaveta, o que era só para saber e já apareceu sai da lista.
    function arruma() { for (const a of saber) if (vistos[a.chave]) guardados[a.chave] = true; refaz() }
    function novidade(chave) { delete vistos[chave]; delete guardados[chave]; conta() }

    // Uma enxurrada de avisos vira poucas contas: uma a cada 40 ms, e não uma por aviso.
    function conta() { if (!volta.running) volta.start() }
    onAbertaChanged: if (aberta) recolhe(); else arruma()
    function refaz() {
        if (aberta) recolhe()
        const e = [], s = [], vivas = {}
        for (let i = 0; i < vigias.count; i++) {
            const a = vigias.objectAt(i)
            if (!a) continue
            vivas[a.chave] = true
            if (Regra.grupo({ acao: teveAcao[a.chave] === true, urgente: a.urgente, semPrazo: a.semPrazo, programa: a.programa, entrada: a.entrada }) === "espera") e.push(a)
            else if (!guardados[a.chave]) s.push(a)
        }
        for (const m of [teveAcao, vistos, guardados]) for (const k in m) if (!vivas[k]) delete m[k]
        espera = e; saber = s
    }

    function lugar(aviso) { return avisos.index(aviso.index, 0) }
    function tira(aviso) { avisos.close(lugar(aviso)) }
    function faz(aviso, nome) {
        const fim = aviso.model.resident ? NM.Notifications.None : NM.Notifications.Close
        if (nome === "") { if (!aviso.model.hasDefaultAction) return traz(aviso); avisos.invokeDefaultAction(lugar(aviso), fim) }
        else avisos.invokeAction(lugar(aviso), nome, fim)
    }
    // Aviso vencido não tem mais ação: "Abrir" traz a janela do programa que o mandou, se ela existe.
    function janela(entrada) { if (entrada) for (let i = 0; i < tarefas.count; i++) if (tarefas.data(tarefas.index(i, 0), TaskManager.AbstractTasksModel.AppId) === entrada + ".desktop") return i; return -1 }
    function traz(aviso) { const i = janela(aviso.entrada); if (i >= 0) { tarefas.requestActivate(tarefas.makeModelIndex(i)); tira(aviso) } }
    // Os botões de um aviso, na ordem em que aparecem. O nome vazio é a ação principal.
    function botoes(aviso) {
        const m = aviso.model, nomes = m.actionNames || [], rotulos = m.actionLabels || [], r = []
        if (m.hasDefaultAction || janela(aviso.entrada) >= 0) r.push({ nome: "", rotulo: Regra.soTexto(m.defaultActionLabel, 24) || "Abrir" })
        for (let i = 0; i < nomes.length && r.length < 4; i++) { const t = Regra.soTexto(rotulos[i], 24); if (t) r.push({ nome: String(nomes[i]), rotulo: t }) }
        return r
    }

    function cala() { const ate = Regra.ateAmanha(new Date()); silencioDaqui = String(ate.getTime()); ajustes.notificationsInhibitedUntil = ate; ajustes.save(); agora = new Date() }
    function fala() { silencioDaqui = ""; ajustes.notificationsInhibitedUntil = undefined; ajustes.save(); agora = new Date() }

    // Ao abrir: se o silêncio venceu com a mesa fechada, ele volta a valer por meio segundo e acaba de novo, e aí o KDE
    // religa o som. Repete porque, logo na entrada, o servidor de som pode ainda não ter respondido ao KDE.
    property Timer religa: Timer {
        property int vezes: 0
        property var vencido: null
        interval: 3000; repeat: true; running: true
        onTriggered: {
            if (vencido) {
                raiz.ajustes.notificationsInhibitedUntil = vencido; raiz.ajustes.save(); vencido = null; interval = 3000
                if (vezes >= 10) stop()
            } else if (Regra.somPreso(raiz.ajustes.notificationsInhibitedUntil, raiz.silencioDaqui, raiz.ajustes.notificationSoundsInhibited, new Date())) {
                vezes++; vencido = raiz.ajustes.notificationsInhibitedUntil; interval = 500
                raiz.ajustes.notificationsInhibitedUntil = new Date(Date.now() + 60000); raiz.ajustes.save()
            } else stop()
        }
    }

    property NM.Settings ajustes: NM.Settings {}
    property NM.Notifications avisos: NM.Notifications {
        showExpired: true; showDismissed: true; showJobs: false
        sortMode: NM.Notifications.SortByDate; groupMode: NM.Notifications.GroupDisabled
        // O que as Configurações do KDE tiram do histórico fica fora daqui também. "@other" é todo programa sem nome
        // conhecido, e vem fora do histórico de fábrica: aqui entra, senão o aviso que ninguém viu se perderia.
        blacklistedDesktopEntries: raiz.ajustes.historyBlacklistedApplications.filter(x => x !== "@other")
        blacklistedNotifyRcNames: raiz.ajustes.historyBlacklistedServices
        urgencies: NM.Notifications.CriticalUrgency | NM.Notifications.NormalUrgency | NM.Notifications.LowUrgency
    }
    property Instantiator vigias: Instantiator {
        model: raiz.avisos
        delegate: QtObject {
            required property int index
            required property var model
            readonly property string chave: String(model.notificationId)
            readonly property string programa: String(model.applicationName || "")
            readonly property string entrada: String(model.desktopEntry || "")
            readonly property bool temAcao: model.hasDefaultAction === true || model.hasReplyAction === true || (model.actionNames || []).length > 0
            readonly property bool urgente: model.urgency === NM.Notifications.CriticalUrgency
            readonly property bool semPrazo: model.timeout === 0
            readonly property date mudou: model.updated && !isNaN(model.updated) ? model.updated : model.created
            onMudouChanged: raiz.novidade(chave)
            // Anotado na chegada: se o programa fecha em seguida, o Plasma tira os botões na hora.
            Component.onCompleted: if (temAcao) raiz.teveAcao[chave] = true
            onTemAcaoChanged: { if (temAcao) raiz.teveAcao[chave] = true; raiz.conta() }
            onUrgenteChanged: raiz.conta()
        }
        onObjectAdded: raiz.conta()
        onObjectRemoved: raiz.conta()
    }
    property Timer volta: Timer { interval: 40; onTriggered: raiz.refaz() }
    property TaskManager.TasksModel tarefas: TaskManager.TasksModel { groupMode: TaskManager.TasksModel.GroupApplications; filterByVirtualDesktop: false }
}
