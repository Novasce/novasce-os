import QtCore
import QtQuick
import QtQuick.Window
import org.kde.kirigami as Kirigami
import org.kde.layershell as LayerShell
import org.kde.milou as Milou
import org.kde.taskmanager as TaskManager

// "Buscar ou pedir": uma tela só. Quem acha é o motor de busca do KDE; aqui mudam a ordem e a cara.
// O pedido à IA ainda não existe: a linha dele fica apagada e não se escolhe.
Window {
    id: tela
    property int sel: 0
    property bool espera: false   // Enter antes de a busca responder: abre o primeiro quando ele chegar
    property var itens: []        // o que a busca achou, na nossa ordem
    readonly property string termo: campo.text.trim()
    readonly property int total: termo ? itens.length : Math.min(4, atalhos.count)
    readonly property int corpo: Math.max(46, Math.min(width * .066, height * .108, 112))
    // Só o que a pessoa procura pelo nome. Comando de terminal, atalho de site e sair da sessão ficam de fora.
    readonly property var fontes: ["krunner_services", "krunner_systemsettings", "krunner_placesrunner", "krunner_recentdocuments", "baloosearch", "locations", "calculator", "unitconverter"]
    // Os da casa: os quatro primeiros aparecem antes de digitar, e todos se acham por este nome.
    // Uma lista de arquivos vale o primeiro que existir: o Tenancy instalado passa na frente do da web, como na linha.
    readonly property var daCasa: [[["com.novasce.Tenancy", "novasce-tenancy"], "Tenancy", "tenancy"], ["org.kde.dolphin", "Arquivos", "arquivos"], ["com.google.Chrome", "Internet", "internet"], ["systemsettings", "Ajustes", "ajustes"], ["novasce-whatsapp", "WhatsApp", "conversas"], ["novasce-claude", "Claude", "ia"], ["md.obsidian.Obsidian", "Notas", "notas"]]
        .map(a => [[].concat(a[0]).find(id => String(StandardPaths.locate(StandardPaths.GenericDataLocation, "applications/" + id + ".desktop")) !== "") || "", a[1], a[2], [].concat(a[0])])
        .filter(a => a[0])
    // O que ficou para trás (o Tenancy da web, com o instalado na frente) também não aparece na busca: um Tenancy só.
    readonly property var reservas: daCasa.flatMap(a => a[3].filter(id => id !== a[0]))

    function abre() { campo.text = ""; sel = 0; espera = false; visible = true; campo.forceActiveFocus() }
    function fecha() { visible = false }
    function troca() { visible ? fecha() : abre() }
    function roda(i) {
        if (i < 0 || i >= total) return
        const casa = termo ? itens[i].casa : i
        if (casa >= 0) { atalhos.requestActivate(atalhos.makeModelIndex(casa)); fecha() }
        else if (busca.run(busca.index(itens[i].linha, 0))) fecha()
    }
    function entra() { if (termo && (relogio.running || busca.querying)) espera = true; else roda(sel) }
    function liso(s) { return String(s).normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase() }
    // O KDE mistura palavra-chave com nome: primeiro o que começa pelo termo, depois o que tem o termo no nome, depois o resto.
    function arruma() {
        const q = liso(termo), l = []
        for (let i = 0; q && i < atalhos.count; i++) {
            const a = app(atalhos.data(atalhos.makeModelIndex(i), TaskManager.AbstractTasksModel.LauncherUrlWithoutIcon))
            if (a && liso(a[1]).startsWith(q)) l.push({ linha: -1, casa: i, id: a[0], nome: a[1], tipo: "Aplicativo", figura: figura(a[2]), peso: -1 })
        }
        for (let i = 0; q && i < busca.rowCount(); i++) {
            const x = busca.index(i, 0)
            const id = String(busca.data(x, Milou.ResultsModel.IdRole))
            if (!fontes.some(f => id.startsWith(f)) || l.some(c => c.id && id.includes(c.id + ".desktop")) || reservas.some(r => id.includes(r + ".desktop"))) continue
            const nome = String(busca.data(x, Qt.DisplayRole)).replace(/<[^>]*>/g, ""), n = liso(nome)
            l.push({ linha: i, casa: -1, nome: nome, tipo: String(busca.data(x, Milou.ResultsModel.CategoryRole) || ""), figura: busca.data(x, Qt.DecorationRole), peso: n.startsWith(q) ? 0 : n.includes(" " + q) ? 1 : n.includes(q) ? 2 : 3 })
        }
        const certo = l.some(x => x.peso < 2) // achou pelo nome: a palavra-chave só atrapalha
        itens = l.filter(x => !certo || x.peso < 2).sort((a, b) => a.peso - b.peso || a.linha - b.linha).slice(0, 5)
        if (espera && itens.length && !busca.querying) { espera = false; roda(0) }
    }
    function app(url) { return daCasa.find(a => String(url).includes(a[0] + ".desktop")) }
    function figura(nome) { return StandardPaths.locate(StandardPaths.GenericDataLocation, "novasce/cara-nova/icones/" + nome + ".svg") }

    color: "#ffffff"; flags: Qt.FramelessWindowHint; title: "Buscar ou pedir"
    LayerShell.Window.scope: "novasce-busca"
    LayerShell.Window.layer: LayerShell.Window.LayerTop
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    LayerShell.Window.exclusionZone: -1
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityExclusive
    LayerShell.Window.wantsToBeOnActiveScreen: true

    TaskManager.TasksModel { id: atalhos; launcherList: tela.daCasa.map(a => "applications:" + a[0] + ".desktop"); launchInPlace: true; sortMode: TaskManager.TasksModel.SortManual; groupMode: TaskManager.TasksModel.GroupApplications; filterByVirtualDesktop: false }
    Timer { id: relogio; interval: 90; onTriggered: busca.queryString = tela.termo }
    Milou.ResultsModel {
        id: busca
        limit: 30
        onRowsInserted: tela.arruma(); onRowsRemoved: tela.arruma(); onRowsMoved: tela.arruma(); onModelReset: tela.arruma(); onDataChanged: tela.arruma()
        onQueryingChanged: if (!querying) { tela.arruma(); tela.espera = false }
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
        onTextChanged: { tela.sel = 0; tela.espera = false; if (tela.termo) relogio.restart(); else { relogio.stop(); busca.queryString = ""; tela.itens = [] } }
        Keys.onPressed: e => {
            if (e.key === Qt.Key_Escape) tela.fecha()
            else if (e.key === Qt.Key_Down || e.key === Qt.Key_Up) tela.sel = tela.total ? (tela.sel + (e.key === Qt.Key_Down ? 1 : -1) + tela.total) % tela.total : 0
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) tela.entra()
            else return
            e.accepted = true
        }
        Text { visible: !campo.text; text: "O que você procura?"; font: campo.font; color: "#6B7578" }
    }
    Column {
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
        Linha { visible: tela.termo !== "" && !tela.itens.length && !busca.querying && !relogio.running; nome: "Nada com esse nome"; desenho: "search" }
        Linha { nome: "Pedir à IA"; lado: "Ainda não ligado"; desenho: tela.figura("ia") }
    }
}
