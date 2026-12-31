import QtQuick
import org.kde.plasma.plasma5support as P5Support
import "../../../../wallpapers/com.novasce.frequencia/contents/ui" as Casa

// "Sem internet" no alto da mesa. O toque abre a Rede, que diz desde quando, o que continua e o que espera a volta.
Item {
    id: s
    property Casa.Internet internet: Casa.Internet {}
    visible: internet.fora
    width: palavra.implicitWidth + 28; height: 40
    function abre() { programas.disconnectSource(rede); programas.connectSource(rede) }
    // Sem os Ajustes da casa (cópia só na conta), abre a página de rede do KDE.
    readonly property string rede: "command -v novasce-ajustes >/dev/null && setsid -f novasce-ajustes rede || setsid -f systemsettings kcm_networkmanagement"
    P5Support.DataSource { id: programas; engine: "executable"; onNewData: name => disconnectSource(name) }
    Accessible.role: Accessible.Button
    Accessible.name: internet.resumo
    Accessible.onPressAction: abre()
    Rectangle { anchors.fill: parent; color: "#00666C"; opacity: toque.pressed ? .14 : toque.containsMouse ? .07 : 0; Behavior on opacity { NumberAnimation { duration: 160 } } }
    Text { id: palavra; anchors.centerIn: parent; text: "Sem internet"; color: "#060808"; font { family: "Inter Tight"; pixelSize: 16; letterSpacing: -.2 } }
    MouseArea { id: toque; anchors.fill: parent; hoverEnabled: true; onClicked: s.abre() }
}
