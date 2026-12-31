import QtQuick
import org.kde.kwin as KWin

// A palavra "Ao lado" na moldura: divide a tela com a última janela usada; outro toque separa. O que ela faz mora no
// programa do KWin com.novasce.aolado. Vem por um Loader: se um dia não abrir, some só esta palavra, e não a moldura.
Item {
    id: b
    width: medida.implicitWidth + 26; height: 36
    Rectangle { anchors.fill: parent; color: "#00666C"; opacity: area.pressed ? .14 : area.containsMouse ? .07 : 0; Behavior on opacity { NumberAnimation { duration: 160 } } }
    Text { id: medida; anchors.centerIn: parent; text: "Ao lado"; font { family: "Inter Tight"; pixelSize: 15; letterSpacing: -.2 } color: area.containsMouse ? "#060808" : "#3A4245" }
    // O aperto já traz a janela para a frente: ao soltar, a da frente é esta.
    MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; onClicked: chama.call() }
    KWin.DBusCall { id: chama; service: "org.kde.kglobalaccel"; path: "/component/kwin"; dbusInterface: "org.kde.kglobalaccel.Component"; method: "invokeShortcut"; arguments: ["novasce-ao-lado"] }
}
