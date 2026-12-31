pragma Singleton
import QtQuick

// O que as telas dividem quando há mais de um monitor: a mesma senha digitada, a mesma resposta.
QtObject {
    property string senha
    property bool mostra: false
    property bool pediu: false // o KDE está esperando a senha agora
    property bool guardada: false // Enter antes de o KDE pedir: vai assim que ele pedir
    property bool conferindo: false
    property bool aberta: false // passou sem pedir senha: conta sem senha
    property string aviso
    property string recado // o que o sistema disse nesta tentativa
    property var ativa: null // o monitor que recebe o teclado
}
