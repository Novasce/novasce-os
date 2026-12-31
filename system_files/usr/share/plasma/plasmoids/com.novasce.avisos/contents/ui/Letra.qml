import QtQuick

// Toda letra daqui é texto puro: aviso é escrito por qualquer programa.
Text {
    textFormat: Text.PlainText
    color: Pele.preto
    elide: Text.ElideRight
    font { family: Pele.letra; pixelSize: Pele.texto; letterSpacing: Pele.aperto }
}
