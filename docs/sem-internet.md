# Sem internet

Uma fonte só responde se há internet, por que não e desde quando: o serviço `novasce-internet`. Janela, mesa, barra e script perguntam a ele, e ninguém mais conta a hora.

## Como funciona

- O serviço ouve o NetworkManager pelo barramento da máquina e responde em `com.novasce.Internet` (`Estado`, em JSON). A unidade tem `PrivateNetwork=yes`: ele não usa a rede, nem tem como.
- **A hora é a da queda** e não muda se o motivo mudar no meio. Ela mora em `/run/novasce-internet/estado.json`: sobrevive a fechar a sessão e some quando a máquina reinicia.
- **Máquina que ligou sem rede** diz "Desde que o computador ligou". Queda que aconteceu com o serviço parado fica sem hora: ninguém viu, e a tela não inventa.
- **Quem percebe que a rede parou de responder é o NetworkManager**, que confere de tempos em tempos (uns 5 minutos). Quando uma janela da casa falha por causa da rede, ela pede a ele que confira na hora (`novasce_internet::conferir`), uma vez por falha.
- Na mão: `/usr/libexec/novasce/novasce-internet agora` diz o estado (sai com 0 se há internet, 1 se não há rede nenhuma, 3 se há rede e a internet não responde, 2 se não souber), e `esperar` volta quando a internet voltar ou quando aparecer uma rede.

## Quem para e quem só avisa

O NetworkManager confere um endereço só. A rede de uma empresa pode barrar esse endereço com todo o resto funcionando. Por isso:

| O que houve | A tela | O trabalho |
|---|---|---|
| Wi-Fi desligado, ou nenhuma rede conectada | diz que falta internet | para, e a volta o acorda |
| Rede ligada sem resposta, ou pedindo uma página | pode avisar | segue tentando, no mesmo ritmo de quando há internet |
| O serviço não respondeu | não diz nada | segue tentando |

- Quem decide é `Estado::sem_rede` (Rust), `semRede` (`ui/src/internet.ts`) e o código 1 do `agora` (script). Nenhum programa compara o motivo por conta própria.
- **O que dá certo conta como internet:** `Vigia::respondeu` anota, e o programa não culpa mais a internet até o sistema avisar de outra mudança. Isso vale dentro de cada programa. A linha da mesa vem só do sistema: numa rede que barra a conferência ela continua dizendo "Sem internet" com tudo funcionando.
- A rede que aparece depois de não haver nenhuma também acorda quem esperava, mesmo que a internet ainda não responda à conferência.

| O que houve | O que a tela diz |
|---|---|
| Wi-Fi desligado | O Wi-Fi está desligado. |
| Wi-Fi ligado, e nada responde | O Wi-Fi está ligado, mas a rede não responde. |
| A rede pede login | A rede pede que você entre numa página. Abra o navegador para continuar. |
| Nenhuma rede conectada | Nenhuma rede está conectada. |
| Cabo ligado, e nada responde | O cabo está ligado, mas a rede não responde. |

As frases das janelas saem de `ui/src/internet.ts`; as da mesa, de `com.novasce.frequencia/contents/ui/internet.js`.

## O que continua e o que espera

Linha nova só entra com o código que a prova.

| Linha | O que prova |
|---|---|
| As notas e os documentos já baixados | pastas locais em `novasce-casa/src/caminhos.rs`; `guardar_aqui`, em `novasce-sincronizar/src/brain.rs`, guarda sem rede |
| Falar em vez de digitar | `novasce-voz/src/whisper.rs`: programa e modelo na própria máquina |
| Os aplicativos instalados neste computador | `novasce-casa/src/flatpak.rs`. Os que abrem um site (`libexec/novasce/abrir-web`) não contam |
| O Tenancy e a IA | `novasce-casa/src/abrir.rs` e `url_web`, em `novasce-comecar/src/ias.rs`: são sites |
| A cópia na nuvem | a volta acorda o `novasce-sincronizar/src/main.rs` |
| O pedido de ajuda, que sai sozinho | a volta acorda o `ciclo_chamados` da barra (`novasce-barra/src/volta.rs`); a fila é a de `novasce-chamados` |

A conta da Sala não tem notas nem nuvem, e as duas linhas não aparecem nela.

## A volta

- Ninguém bate na rede só para saber se ela voltou: barra, nuvem, Meu dia, Começar, Ajuda e Sala recebem o aviso do serviço, e tentam na hora.
- O Meu dia só abre a janela se a volta vier em até 10 minutos da chegada da pessoa. Depois, é um aviso com botão (`docs/tenancy-instalado.md`).
- Os aplicativos que vêm com a casa também chegam na volta: o `novasce-aplicativos.service` refaz o pedido que o Flatpak fez ao ligar.
- Nas janelas, `useNaVolta` (`ui/src/internet.ts`) refaz o que falhou por falta de internet, uma vez por melhora. Só use em ação que pode repetir sem dobrar nada.
- "Sem internet" só se diz quando ela falta. Com a internet de pé e o Tenancy, o GitHub ou o Drive fora, a frase diz quem não respondeu.

## Texto de falha

Primeiro o que não aconteceu ("Nada do que você fez se perdeu."), depois o que fazer. Vazio diz o que vai aparecer ali. Sem permissão diz quem pode.
