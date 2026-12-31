# Sem internet

Uma fonte só responde se há internet, por que não e desde quando: o serviço `novasce-internet`. Janela, mesa, barra e script perguntam a ele, e ninguém mais conta a hora.

## Como funciona

- O serviço ouve o NetworkManager pelo barramento da máquina e responde em `com.novasce.Internet` (`Estado`, em JSON). A unidade tem `PrivateNetwork=yes`: ele não usa a rede, nem tem como.
- **A hora é a da queda** e não muda se o motivo mudar no meio. Ela mora em `/run/novasce-internet/estado.json`: sobrevive a fechar a sessão e some quando a máquina reinicia.
- **Máquina que ligou sem rede** diz "Desde que o computador ligou". Queda que aconteceu com o serviço parado fica sem hora: ninguém viu, e a tela não inventa.
- **Quem percebe que a rede parou de responder é o NetworkManager**, que confere de tempos em tempos (uns 5 minutos). Quando uma janela da casa falha por causa da rede, ela pede a ele que confira na hora (`novasce_internet::conferir`), uma vez por falha.
- Na mão: `/usr/libexec/novasce/novasce-internet agora` diz o estado (sai com 1 se falta internet, 2 se não souber), e `esperar` volta quando houver internet.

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

- Ninguém bate na rede para saber se ela voltou: barra, nuvem, Meu dia, Começar, Ajuda e Sala esperam o aviso do serviço. Sem resposta do serviço, seguem tentando de tempos em tempos, como antes.
- Nas janelas, `useNaVolta` (`ui/src/internet.ts`) refaz o que falhou por falta de internet, uma vez por queda. Só use em ação que pode repetir sem dobrar nada.
- "Sem internet" só se diz quando ela falta. Com a internet de pé e o Tenancy, o GitHub ou o Drive fora, a frase diz quem não respondeu.

## Texto de falha

Primeiro o que não aconteceu ("Nada do que você fez se perdeu."), depois o que fazer. Vazio diz o que vai aparecer ali. Sem permissão diz quem pode.
