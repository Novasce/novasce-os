# Os dias ruins: senha esquecida, perda, troca e saída

Cada um tem uma tela que diz três coisas: o que já foi cortado, o que falta e o que volta sozinho. Nenhuma corta nada sozinha, e nenhuma diz "cortado" sem saber.

## Onde mora cada um

| Caso | Na máquina | No Tenancy |
|---|---|---|
| Senha esquecida | o código na tela de entrar (`novasce-login-qr`) e em `novasce-ajuda --esqueci` (`apps/ajuda/src/Esqueci.tsx`) | o pedido, no celular, e em que pé ele está |
| Máquina perdida | nada: quem a achou não recebe instrução nenhuma dela | a página da máquina: marcar, conferir os cortes, desfazer |
| Troca de máquina | a volta, no Começar (`apps/comecar/src/DeVolta.tsx`) | marcar a antiga como perdida, se ela sumiu |
| Pessoa que sai | nada | a tela de quem cuida das pessoas |

## O que a máquina faz em cada um

- **Senha esquecida:** quem troca é uma pessoa, com a máquina na mão. Não há caminho por aqui, e não se cria um.
- **Perdida:** o registro dela deixa de valer, e ela para de mandar sinal (`novasce-sinal`, "token-recusado"). A conta e os arquivos continuam nela, atrás da cifra do disco. Achada, pede um código novo no Preparar.
- **Troca:** o Começar sabe que a pessoa já teve outra máquina pelo `returning` de `GET /os/me/comecar`.
