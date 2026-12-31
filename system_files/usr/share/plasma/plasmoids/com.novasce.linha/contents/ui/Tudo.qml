import QtCore
import QtQuick
import QtQuick.Window
import org.kde.kirigami as Kirigami
import org.kde.layershell as LayerShell
import org.kde.taskmanager as TaskManager

// "Tudo": as janelas abertas de aplicativos que não moram na linha, uma por linha, para trazer à frente ou fechar. Embaixo,
// sempre no mesmo lugar, a Loja e as Senhas, para abrir.
// A janela ocupa o espaço entre as duas barras, transparente: um toque fora da lista fecha.
Window {
    id: tela
    property var mora: url => false   // diz se a janela é de um aplicativo da linha
    property int quantas: 0
    property bool naFrente: false     // uma das janelas daqui é a da frente
    property int sel: 0
    property bool noFechar: false     // a escolha está no "Fechar" da linha: seta para a direita e Enter

    // [arquivo .desktop, nome]: as portas da casa que não têm lugar na linha. Sem o arquivo, não aparecem.
    readonly property var portas: [["novasce-loja", "Loja"], ["novasce-senhas", "Senhas"]]
        .filter(p => String(StandardPaths.locate(StandardPaths.GenericDataLocation, "applications/" + p[0] + ".desktop")) !== "")
    readonly property int total: quantas + portas.length // a escolha anda pelas janelas e depois pelas portas

    function abre() { sel = 0; noFechar = false; visible = true; foco.forceActiveFocus() }
    function fecha() { visible = false }
    function troca() { visible ? fecha() : abre() }
    function confere() {
        let n = 0, f = false
        for (let i = 0; i < linhas.count; i++) { const l = linhas.itemAt(i); if (l && l.daqui) { l.vez = n++; f = f || l.model.IsActive === true } }
        quantas = n; naFrente = f; sel = Math.max(0, Math.min(sel, total - 1))
    }
    function qual(vez) { for (let i = 0; i < linhas.count; i++) if (linhas.itemAt(i)?.daqui && linhas.itemAt(i).vez === vez) return i; return -1 }
    function porta(n) { // o KDE abre pelo arquivo, como na busca
        for (let i = 0; i < atalhos.count; i++) if (String(atalhos.data(atalhos.makeModelIndex(i), TaskManager.AbstractTasksModel.LauncherUrlWithoutIcon)).includes(portas[n][0] + ".desktop")) { atalhos.requestActivate(atalhos.makeModelIndex(i)); return fecha() }
    }
    function traz(vez) { if (vez >= quantas) { if (vez < total) porta(vez - quantas); return } const i = qual(vez); if (i >= 0) { janelas.requestActivate(janelas.makeModelIndex(i)); fecha() } }
    function encerra(vez) { const i = qual(vez); noFechar = false; if (i >= 0) janelas.requestClose(janelas.makeModelIndex(i)) }
    function anda(passo) { noFechar = false; if (total) sel = (sel + passo + total) % total; if (sel < quantas) { rolo.contentY = Math.max(Math.min(rolo.contentY, sel * 58), (sel + 1) * 58 - rolo.height) } }

    color: "transparent"; flags: Qt.FramelessWindowHint; title: "Tudo"
    LayerShell.Window.scope: "novasce-tudo"
    LayerShell.Window.layer: LayerShell.Window.LayerTop
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    LayerShell.Window.exclusionZone: 0
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityExclusive
    LayerShell.Window.wantsToBeOnActiveScreen: true

    TaskManager.TasksModel { id: janelas; groupMode: TaskManager.TasksModel.GroupDisabled; sortMode: TaskManager.TasksModel.SortDisabled; filterByVirtualDesktop: false }
    TaskManager.TasksModel { id: atalhos; launcherList: tela.portas.map(p => "applications:" + p[0] + ".desktop"); launchInPlace: true; sortMode: TaskManager.TasksModel.SortManual; groupMode: TaskManager.TasksModel.GroupApplications; filterByVirtualDesktop: false }

    component Letra: Text { font { family: "Inter Tight"; pixelSize: 16; letterSpacing: -.2 } color: "#060808"; textFormat: Text.PlainText; elide: Text.ElideRight }

    MouseArea { anchors.fill: parent; onClicked: tela.fecha() }
    Rectangle {
        anchors { right: parent.right; bottom: parent.bottom; rightMargin: 10 }
        width: Math.min(560, parent.width - 20); height: 58 + Math.max(58, rolo.height) + tela.portas.length * 58
        color: "#ffffff"; border { width: 1; color: "#CED0D1" }
        MouseArea { anchors.fill: parent } // o toque dentro da lista não fecha
        Letra { x: 18; height: 58; verticalAlignment: Text.AlignVCenter; text: "Aberto fora da linha"; font.pixelSize: 14; color: "#3A4245" }
        Letra { visible: !tela.quantas; x: 18; y: 58; height: 58; verticalAlignment: Text.AlignVCenter; text: "Nada por aqui agora"; color: "#6B7578" }
        Flickable {
            id: rolo
            y: 58; width: parent.width; height: Math.min(tela.quantas * 58, Math.max(58, Math.floor((tela.height - 70) / 58 - tela.portas.length) * 58)); contentHeight: tela.quantas * 58; clip: true; boundsBehavior: Flickable.StopAtBounds
            Repeater {
                id: linhas
                model: janelas
                onItemRemoved: Qt.callLater(tela.confere)
                Item {
                    id: l
                    required property int index
                    required property var model
                    property int vez: 0
                    readonly property bool daqui: model.IsWindow === true && !tela.mora(model.LauncherUrlWithoutIcon)
                    readonly property bool ativa: model.IsActive === true
                    readonly property bool on: daqui && tela.sel === vez
                    onDaquiChanged: Qt.callLater(tela.confere)
                    onAtivaChanged: Qt.callLater(tela.confere)
                    onIndexChanged: Qt.callLater(tela.confere)
                    Component.onCompleted: Qt.callLater(tela.confere)
                    visible: daqui; y: vez * 58; width: rolo.width; height: 58
                    Accessible.role: Accessible.ListItem
                    Accessible.name: titulo.text
                    Accessible.onPressAction: tela.traz(vez)
                    Rectangle { anchors.fill: parent; color: "#00666C"; opacity: toque.pressed ? .14 : l.on ? .08 : 0 }
                    Rectangle { x: 18; width: parent.width - 36; height: 1; color: "#3A4245"; opacity: .2 }
                    Kirigami.Icon { x: 18; anchors.verticalCenter: parent.verticalCenter; width: 22; height: 22; source: l.model.decoration }
                    Letra { id: titulo; x: 54; width: parent.width - x - fechar.width - 12; anchors.verticalCenter: parent.verticalCenter; text: l.model.display || l.model.AppName || "Janela sem nome"; color: l.on ? "#00545A" : "#060808" }
                    MouseArea { id: toque; anchors.fill: parent; hoverEnabled: true; onPositionChanged: { tela.sel = l.vez; tela.noFechar = false } onClicked: tela.traz(l.vez) }
                    Item {
                        id: fechar
                        anchors.right: parent.right; width: 84; height: parent.height
                        Accessible.role: Accessible.Button
                        Accessible.name: "Fechar " + titulo.text
                        Accessible.onPressAction: janelas.requestClose(janelas.makeModelIndex(l.index))
                        readonly property bool on: l.on && tela.noFechar
                        Rectangle { anchors.fill: parent; color: "#00666C"; opacity: fechar.on ? .14 : 0 }
                        Letra { anchors.centerIn: parent; text: "Fechar"; font.pixelSize: 14; color: some.containsMouse || fechar.on ? "#00545A" : "#3A4245" }
                        MouseArea { id: some; anchors.fill: parent; hoverEnabled: true; onClicked: janelas.requestClose(janelas.makeModelIndex(l.index)) }
                    }
                }
            }
        }
        Repeater {
            model: tela.portas
            Item {
                id: p
                required property int index
                required property var modelData
                readonly property int vez: tela.quantas + index
                readonly property bool on: tela.sel === vez
                y: parent.height - (tela.portas.length - index) * 58; width: rolo.width; height: 58
                Accessible.role: Accessible.ListItem
                Accessible.name: "Abrir " + modelData[1]
                Accessible.onPressAction: tela.traz(vez)
                Rectangle { anchors.fill: parent; color: "#00666C"; opacity: dedo.pressed ? .14 : p.on ? .08 : 0 }
                Rectangle { x: 18; width: parent.width - 36; height: 1; color: "#3A4245"; opacity: .2 }
                Kirigami.Icon { x: 18; anchors.verticalCenter: parent.verticalCenter; width: 22; height: 22; source: p.modelData[0] }
                Letra { x: 54; anchors.verticalCenter: parent.verticalCenter; text: p.modelData[1]; color: p.on ? "#00545A" : "#060808" }
                Letra { anchors.right: parent.right; width: 84; height: parent.height; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; text: "Abrir"; font.pixelSize: 14; color: "#3A4245" }
                MouseArea { id: dedo; anchors.fill: parent; hoverEnabled: true; onPositionChanged: { tela.sel = p.vez; tela.noFechar = false } onClicked: tela.traz(p.vez) }
            }
        }
        Item {
            id: foco
            focus: true
            Keys.onPressed: e => {
                if (e.isAutoRepeat && ![Qt.Key_Down, Qt.Key_Up].includes(e.key)) {} // tecla presa não fecha uma janela atrás da outra
                else if (e.key === Qt.Key_Escape) tela.fecha()
                else if (e.key === Qt.Key_Down || e.key === Qt.Key_Up) tela.anda(e.key === Qt.Key_Down ? 1 : -1)
                else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) tela.noFechar ? tela.encerra(tela.sel) : tela.traz(tela.sel)
                else if (e.key === Qt.Key_Right || e.key === Qt.Key_Left) tela.noFechar = e.key === Qt.Key_Right && tela.sel < tela.quantas
                else if (e.key === Qt.Key_Delete) tela.encerra(tela.sel)
                else return
                e.accepted = true
            }
        }
    }
}
