import QtQuick
import org.kde.plasma.plasmoid

// O fundo da tela de entrar. A caixa da senha é de outro programa, o do KDE, e não depende daqui.
// Este arquivo só tem o que não falha: o branco, sem o qual a letra escura do KDE some no preto, e o cartão
// "Esqueceu a senha?". O desenho mora no Entrada.qml: com erro lá, fica o branco, o cartão e a caixa da senha.
WallpaperItem {
    id: raiz
    Rectangle { anchors.fill: parent; color: "#ffffff" }
    Loader { anchors.fill: parent; source: "Entrada.qml" }

    // O KDE desfoca o fundo quando a pessoa começa a entrar. O cartão fica por cima disso, para o celular ler.
    Image {
        parent: raiz.Window.contentItem ?? raiz
        z: 3
        anchors.fill: parent
        source: raiz.configuration.cartao || ""
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        smooth: true
    }
}
