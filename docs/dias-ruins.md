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

## Regras das duas telas da máquina

- **A volta só promete o que segue sozinho** (`resumo`, em `DeVolta.tsx`). Item com botão espera um toque; sem internet, nada aparece como "trazendo".
- **Sem a lista dos espaços e sem internet, a tela diz que não sabe.** Calar pareceria que não há nenhum.
- **O que não volta está dito:** Downloads e o que ainda não tinha subido ficaram na máquina antiga.
- **A tela da senha responde com código ou sem:** nada foi cortado, falta uma pessoa, os arquivos continuam. O texto da tela de entrar é outro (`novasce-chamados/src/esqueci.rs`) e não mudou.

## O roteiro no notebook

Só com uma conta de teste e arquivos de teste.

1. Na tela de entrar, apontar o celular para o código e pedir a troca. O celular diz qual é a máquina.
2. Como administrador, com a máquina na mão, trocar a senha da conta de teste. Entrar e conferir que Documentos, Brain e Downloads continuam lá.
3. Anotar se o Wi-Fi e os aplicativos pediram a senha deles de novo: é o que a tela avisa.
4. No Tenancy, marcar o notebook como perdido. Nele, `sudo systemctl start novasce-sinal` e `journalctl -u novasce-sinal -n 5`: o sinal é recusado. O notebook só fala uma vez por dia sozinho.
5. Desfazer no Tenancy, pedir um código novo no Preparar e aprovar escolhendo a mesma máquina. Os arquivos continuam.
6. Noutro computador, entrar com a mesma conta: o Começar abre na volta. Desligar o Wi-Fi e conferir que nada aparece como "trazendo".
7. Ligar o Wi-Fi e esperar: Documentos chega sozinho, e um arquivo deixado em Downloads no antigo não aparece no novo.
