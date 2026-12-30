import QtCore
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore
import org.kde.taskmanager as TaskManager

// A linha de aplicativos: os da casa, com nome, e depois os outros que estiverem abertos.
// Um aplicativo que não está instalado não aparece; instalado depois, aparece na próxima entrada.
PlasmoidItem {
    id: raiz
    preferredRepresentation: fullRepresentation
    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    Layout.fillWidth: true
    Layout.fillHeight: true
    Component.onCompleted: Plasmoid.configuration.vivo = String(Date.now())

    // [arquivo .desktop, nome na linha, ícone]. Uma lista de arquivos vale o primeiro que existir:
    // o Tenancy instalado (com.novasce.Tenancy, do Flatpak) passa na frente do Tenancy da web.
    readonly property var apps: [[["com.novasce.Tenancy", "novasce-tenancy"], "Tenancy", "tenancy"], ["novasce-whatsapp", "WhatsApp", "conversas"], ["novasce-claude", "Claude", "ia"], ["org.kde.dolphin", "Arquivos", "arquivos"], ["com.google.Chrome", "Internet", "internet"], ["md.obsidian.Obsidian", "Notas", "notas"], ["systemsettings", "Ajustes", "ajustes"]]
        .map(a => [[].concat(a[0]).find(id => String(StandardPaths.locate(StandardPaths.GenericDataLocation, "applications/" + id + ".desktop")) !== "") || "", a[1], a[2]])
        .filter(a => a[0])

    TaskManager.TasksModel {
        id: tarefas
        launcherList: raiz.apps.map(a => "applications:" + a[0] + ".desktop")
        sortMode: TaskManager.TasksModel.SortManual
        launchInPlace: true
        groupMode: TaskManager.TasksModel.GroupApplications
        filterByVirtualDesktop: false
    }
    fullRepresentation: Item {
        Rectangle { x: 24; width: parent.width - 48; height: 1; color: "#3A4245"; opacity: .2 }
        Row {
            x: 10; width: parent.width - 20; height: parent.height
            Repeater {
                model: tarefas
                Item {
                    id: um
                    required property int index
                    required property var model
                    readonly property var app: raiz.apps.find(a => String(model.LauncherUrlWithoutIcon).includes(a[0] + ".desktop")) || ["", model.AppName || model.display, ""]
                    readonly property bool aberto: model.IsWindow === true || model.IsGroupParent === true
                    width: parent.width / Math.max(1, tarefas.count); height: parent.height
                    Accessible.role: Accessible.Button
                    Accessible.name: app[1]
                    Accessible.onPressAction: toque.abre()
                    Rectangle { anchors.fill: parent; color: "#00666C"; opacity: toque.pressed ? .14 : toque.containsMouse ? .07 : 0; Behavior on opacity { NumberAnimation { duration: 160 } } }
                    Rectangle { x: 14; y: -1; height: 3; width: um.aberto ? (um.model.IsActive ? parent.width - 14 : (parent.width - 14) * .3) : 0; color: "#00666C"; Behavior on width { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } } }
                    Kirigami.Icon { x: 14; y: 28; width: 26; height: 26; source: um.app[2] ? StandardPaths.locate(StandardPaths.GenericDataLocation, "novasce/cara-nova/icones/" + um.app[2] + ".svg") : um.model.decoration }
                    Text { x: 14; y: 62; width: parent.width - 20; elide: Text.ElideRight; text: um.app[1]; textFormat: Text.PlainText; font { family: "Inter Tight"; pixelSize: 16; letterSpacing: -.2 } color: "#060808" }
                    MouseArea {
                        id: toque
                        anchors.fill: parent; hoverEnabled: true
                        function abre() { const i = tarefas.makeModelIndex(um.index); um.model.IsActive ? tarefas.requestToggleMinimized(i) : tarefas.requestActivate(i) }
                        onClicked: abre()
                    }
                }
            }
        }
    }
}
