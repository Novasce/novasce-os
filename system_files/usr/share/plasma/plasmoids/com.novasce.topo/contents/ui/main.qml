import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore

// O começo da barra de cima: o cata-vento e "Buscar ou pedir". Os sinais e o relógio são os do KDE, ao lado.
PlasmoidItem {
    id: raiz
    preferredRepresentation: fullRepresentation
    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    Plasmoid.onActivated: busca.troca() // Super + Espaço, ou só Super
    Layout.fillWidth: true
    Layout.fillHeight: true
    Component.onCompleted: Plasmoid.configuration.vivo = String(Date.now())

    Busca { id: busca }

    fullRepresentation: Item {
        Botao { x: 14; y: (parent.height - height) / 2; texto: "Buscar ou pedir"; onClicado: busca.troca() }
    }
}
