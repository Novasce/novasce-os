import QtQuick
import QtQuick.Layouts
import org.kde.plasma.plasmoid
import org.kde.plasma.clock
import org.kde.plasma.core as PlasmaCore

// O fim da barra de cima: o relógio, com o número de avisos que esperam a pessoa. O toque abre a gaveta.
PlasmoidItem {
    id: raiz
    preferredRepresentation: fullRepresentation
    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    Plasmoid.onActivated: gaveta.troca()
    Component.onCompleted: Plasmoid.configuration.vivo = String(Date.now())

    Clock { id: relogio; onDateTimeChanged: avisos.agora = new Date() }
    Avisos { id: avisos; silencioDaqui: Plasmoid.configuration.silencio; onSilencioDaquiChanged: Plasmoid.configuration.silencio = silencioDaqui }
    Gaveta { id: gaveta; avisos: avisos }

    fullRepresentation: Relogio {
        Layout.minimumWidth: implicitWidth; Layout.preferredWidth: implicitWidth; Layout.maximumWidth: implicitWidth
        Layout.fillHeight: true
        hora: relogio.dateTime; quantos: avisos.espera.length; aberto: gaveta.visible
        onClicado: gaveta.troca()
    }
}
