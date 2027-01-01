import QtQuick
import org.kde.plasma.workspace.dbus as DBus
import "internet.js" as Regra

// Falta internet, e desde quando. Só ouve o serviço da casa: nada aqui usa a rede nem fica perguntando.
// Quem usa: o fundo da mesa e o alto, sempre por um Loader. Se faltar o módulo do Plasma, some só isto.
QtObject {
    id: raiz
    readonly property var estado: Regra.le(casa?.properties?.Estado)
    property bool fora: false
    property date agora: new Date()
    readonly property string resumo: fora ? Regra.resumo(estado, agora) : ""
    onEstadoChanged: if (estado.tem !== false) fora = false

    property DBus.Properties casa: DBus.Properties { busType: DBus.BusType.System; service: "com.novasce.Internet"; path: "/com/novasce/Internet"; iface: "com.novasce.Internet" }
    // Ao acordar e ao trocar de rede a internet falta por um instante: a mesa espera um pouco antes de dizer.
    property Timer espera: Timer { interval: 5000; running: raiz.estado.tem === false && !raiz.fora; onTriggered: { raiz.agora = new Date(); raiz.fora = true } }
    // "hoje" vira "ontem" à meia-noite.
    property Timer dia: Timer { interval: 60000; repeat: true; running: raiz.fora; onTriggered: raiz.agora = new Date() }
}
