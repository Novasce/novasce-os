import QtCore
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore
import org.kde.taskmanager as TaskManager

// A linha de aplicativos: os da casa, com nome, e no fim "Tudo", que guarda o que está aberto e não mora aqui.
// O lugar de cada um sai da lista abaixo, nunca do que está aberto: abrir e fechar não move ninguém.
// Um aplicativo que não está instalado não aparece; instalado depois, aparece na próxima entrada.
PlasmoidItem {
    id: raiz
    preferredRepresentation: fullRepresentation
    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    Layout.fillWidth: true
    Layout.fillHeight: true
    Component.onCompleted: Plasmoid.configuration.vivo = String(Date.now())

    // [arquivo .desktop, nome na linha, ícone]. Uma lista de arquivos vale o primeiro que existir:
    // o Tenancy instalado (com.novasce.Tenancy, do Flatpak) passa na frente do Tenancy da web, e os Ajustes da casa, do
    // painel do KDE, que fica a um toque dentro deles. Com uma lista de nomes, cada arquivo tem o seu: com o Tenancy
    // instalado, IA e Notas são portas dele; sem ele, são o Claude e o Obsidian, como antes.
    readonly property var apps: [[["com.novasce.Tenancy", "novasce-tenancy"], "Tenancy", "tenancy"], ["novasce-whatsapp", "WhatsApp", "conversas"], [["com.novasce.Tenancy", "novasce-claude"], ["IA", "Claude"], "ia"], ["org.kde.dolphin", "Arquivos", "arquivos"], ["com.google.Chrome", "Internet", "internet"], [["com.novasce.Tenancy", "md.obsidian.Obsidian"], "Notas", "notas"], [["novasce-ajustes", "systemsettings"], "Ajustes", "ajustes"]]
        .map(a => { const ids = [].concat(a[0]), n = ids.findIndex(id => String(StandardPaths.locate(StandardPaths.GenericDataLocation, "applications/" + id + ".desktop")) !== ""); return [ids[n] || "", Array.isArray(a[1]) ? a[1][n] : a[1], a[2]] })
        .filter(a => a[0])
    // As portas: os lugares que abrem um programa que já mora antes na linha. A janela dele aparece só no lugar dele.
    readonly property var portas: apps.map((a, i) => i).filter(i => apps.findIndex(a => a[0] === apps[i][0]) < i)
    readonly property int lugares: apps.length + 1
    // O lugar de uma janela na linha, ou -1: essa fica em "Tudo".
    function lugar(url) { const f = String(url).split(/[\/:]/).pop(); return apps.findIndex(a => f === a[0] + ".desktop") }
    function figura(nome) { return StandardPaths.locate(StandardPaths.GenericDataLocation, "novasce/cara-nova/icones/" + nome + ".svg") }

    TaskManager.TasksModel {
        id: tarefas
        launcherList: raiz.apps.filter((a, i) => !raiz.portas.includes(i)).map(a => "applications:" + a[0] + ".desktop")
        sortMode: TaskManager.TasksModel.SortManual
        launchInPlace: true
        groupMode: TaskManager.TasksModel.GroupApplications
        filterByVirtualDesktop: false
    }
    // Um lugar da linha. Aberto, ganha o traço em cima; na frente, o traço vai até o fim.
    component Lugar: Item {
        id: l
        property int vez: 0
        property string nome: ""
        property string conta: ""
        property var desenho
        property bool aberto: false
        property bool naFrente: false
        signal clicado()
        x: vez * width; width: parent ? parent.width / raiz.lugares : 0; height: parent ? parent.height : 0
        Accessible.role: Accessible.Button
        Accessible.name: conta ? nome + ", " + conta : nome
        Accessible.onPressAction: clicado()
        Rectangle { anchors.fill: parent; color: "#00666C"; opacity: toque.pressed ? .14 : toque.containsMouse ? .07 : 0; Behavior on opacity { NumberAnimation { duration: 160 } } }
        Rectangle { x: 14; y: -1; height: 3; width: l.aberto ? (l.naFrente ? parent.width - 14 : (parent.width - 14) * .3) : 0; color: "#00666C"; Behavior on width { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } } }
        Kirigami.Icon { x: 14; y: 28; width: 26; height: 26; source: l.desenho }
        Text { x: 48; y: 32; text: l.conta; font { family: "Inter Tight"; pixelSize: 14 } color: "#3A4245" }
        Text { x: 14; y: 62; width: parent.width - 20; elide: Text.ElideRight; text: l.nome; textFormat: Text.PlainText; font { family: "Inter Tight"; pixelSize: 16; letterSpacing: -.2 } color: "#060808" }
        MouseArea { id: toque; anchors.fill: parent; hoverEnabled: true; onClicked: l.clicado() }
    }

    Tudo { id: tudo; mora: url => raiz.lugar(url) >= 0 }

    fullRepresentation: Item {
        Rectangle { x: 24; width: parent.width - 48; height: 1; color: "#3A4245"; opacity: .2 }
        Item {
            id: fila
            x: 10; width: parent.width - 20; height: parent.height
            // Abre o programa da porta, ou traz a janela dele à frente. Nunca minimiza: quem toca em Notas quer ver o Tenancy.
            function abrePorta(vez) {
                for (let i = 0; i < moram.count; i++) if (moram.itemAt(i).vez === raiz.lugar(raiz.apps[vez][0] + ".desktop")) return tarefas.requestActivate(tarefas.makeModelIndex(i))
            }
            Repeater {
                id: moram
                model: tarefas
                Lugar {
                    id: um
                    required property int index
                    required property var model
                    vez: raiz.lugar(model.LauncherUrlWithoutIcon)
                    visible: vez >= 0
                    nome: visible ? raiz.apps[vez][1] : ""
                    desenho: visible ? raiz.figura(raiz.apps[vez][2]) : ""
                    aberto: model.IsWindow === true || model.IsGroupParent === true
                    naFrente: model.IsActive === true
                    onClicado: { tudo.fecha(); const i = tarefas.makeModelIndex(index); model.IsActive ? tarefas.requestToggleMinimized(i) : tarefas.requestActivate(i) }
                }
            }
            Repeater {
                model: raiz.portas
                Lugar {
                    required property int modelData
                    vez: modelData; nome: raiz.apps[vez][1]; desenho: raiz.figura(raiz.apps[vez][2])
                    onClicado: { tudo.fecha(); fila.abrePorta(vez) }
                }
            }
            Lugar { vez: raiz.apps.length; nome: "Tudo"; conta: tudo.quantas ? String(tudo.quantas) : ""; desenho: raiz.figura("tudo"); aberto: tudo.quantas > 0; naFrente: tudo.naFrente; onClicado: tudo.troca() }
        }
    }
}
