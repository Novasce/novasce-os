import QtQuick

// A linha debaixo da saudação quando falta internet.
Text {
    property Internet internet: Internet {}
    text: internet.resumo
    textFormat: Text.PlainText
    color: "#3A4245"
    font { family: "Inter Tight"; pixelSize: 20; letterSpacing: -.2 }
}
