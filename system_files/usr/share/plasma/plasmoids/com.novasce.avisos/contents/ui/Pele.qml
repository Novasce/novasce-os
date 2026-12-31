pragma Singleton
import QtQuick

// A pele dos avisos: cor, letra e medida. Mudar a aparência é mudar aqui; o que funciona está no Avisos.qml e no regra.js.
QtObject {
    readonly property color branco: "#ffffff"
    readonly property color verde: "#00666C"
    readonly property color preto: "#060808"
    readonly property color chumbo: "#3A4245"
    readonly property color contorno: "#CED0D1"
    readonly property string letra: "Inter Tight"
    readonly property string destaque: "Instrument Serif"
    readonly property int titulo: 46      // título; o resto da gaveta usa texto e apoio
    readonly property int texto: 16
    readonly property int apoio: 14
    readonly property real aperto: -.2    // espaço entre letras do texto
    readonly property int largura: 480
    readonly property int margem: 24
    readonly property int linha: 58       // altura do pé e dos cabeçalhos
    readonly property real passa: .07     // o verde por cima, ao passar e ao apertar
    readonly property real aperta: .14
    readonly property real escolhe: .08
}
