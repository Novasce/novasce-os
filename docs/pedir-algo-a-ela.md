# Pedir algo a ela

Um campo na página do dia dela, no Tenancy, põe um pedido na fila da máquina que trabalha sozinha. Aqui fica o lado da máquina: a fila chega a uma pasta, e quem roda as sessões lê dali. **Nada disto abre uma sessão.**

## O caminho de um pedido

| Passo | Quem faz | Estado |
|---|---|---|
| Escrever e tocar em Pedir. Nasce um cartão "Para a máquina" | a pessoa, no Tenancy | no Tenancy |
| Trazer a fila para `/var/lib/novasce-pedidos` | `novasce-pedidos.timer` | nesta imagem, **desligado** |
| Escolher um pedido, mover o cartão a Fazendo e abrir a sessão | o programa que roda as sessões | **fora desta imagem** |
| Contar que a sessão é aquele pedido | `novasce-sinal dia`, com `pedido` | nesta imagem |
| Mostrar a sessão com o nome do pedido | a página do dia, no Tenancy | no Tenancy |
| Mandar mensagem, publicar, pagar, assinar | ninguém sem o sim de uma pessoa, onde já se dá hoje | não muda |

## A pasta

`/var/lib/novasce-pedidos`, do root, com o grupo `agentes`: só a conta que roda as sessões lê, e ela não grava. Só existe na máquina que trabalha sozinha (`autonoma`).

Um arquivo por pedido que espera a vez, `<id>.json`:

```json
{ "id": "11111111-2222-4333-8444-555555555555", "titulo": "Conferir os textos da ajuda", "texto": "Pedido de Ana, pela página da máquina.", "quem": "Ana" }
```

E o `estado.json`, que diz como foi a última leitura:

| `situacao` | O que é | O que fica na pasta |
|---|---|---|
| `em-dia` | leu agora | o que espera a vez |
| `sem-resposta` | sem rede, ou o Tenancy não respondeu | o da última leitura, na hora de `lidaEm` |
| `recusado` | esta máquina não lê mais a fila | nada |
| `sem-registro` | a máquina não foi registrada | nada |
| `desligada` | o papel não é o de trabalhar sozinha | nada |

- O pedido que a pessoa tirou, ou que alguém começou, sai da pasta na leitura seguinte.
- **O texto é de uma pessoa para uma IA.** Ele vai do Tenancy ao arquivo, e a mais lugar nenhum: o registro só diz quantos esperam. Não pode ir em argumento de comando, que qualquer conta da máquina lê.
- O pedido não dá poder nenhum: a sessão pode o que já podia.

## O que o programa de fora precisa fazer

1. Só pegar com `situacao` em `em-dia` e `lidaEm` de menos de dez minutos: numa leitura velha, a pessoa pode já ter tirado o pedido.
2. **Mover o cartão a Fazendo antes de começar.** É isso que faz o Tirar da fila atrasado ser recusado, em vez de parar uma sessão no meio.
3. Passar o texto à sessão pela entrada padrão ou por arquivo.
4. Anotar com o id do pedido: `{"id":"pedido-1","estado":"rodando","titulo":"Textos da ajuda","quem":"Ana","pessoal":false,"pedido":"11111111-2222-4333-8444-555555555555","processo":4321}`.
5. Anotar `espera` quando ela parar num sim, e `terminou` ou `caiu` no fim. O `pedido` não precisa ir de novo.
6. No fim, levar o cartão à revisão da pessoa. Sessão que caiu deixa o cartão em Fazendo: devolver ao Backlog se for para tentar de novo.

## O campo `pedido` no dia dela

Opcional, só acrescenta. Sem ele o relato é igual ao de antes, e um Tenancy de antes o ignora. Só aceita o id de um cartão: o texto do pedido, mandado por engano, é recusado. Na sessão pessoal não vai, porque a ligação diria do que ela trata.

## Ligar e desligar

```bash
sudo systemctl enable --now novasce-pedidos.timer
sudo systemctl disable --now novasce-pedidos.timer && sudo rm -r /var/lib/novasce-pedidos
```

Nenhum script da casa liga isto, nem numa atualização. Sem o programa de fora, ligar só enche a pasta.

## A prova na máquina

**[só na máquina]** Numa que trabalha sozinha:

1. `systemctl is-enabled novasce-pedidos.timer`: `disabled`. `ls /var/lib/novasce-pedidos`: não existe.
2. Ligar o timer e, na página do dia, pedir "Teste um". Em um minuto há um arquivo com o nome do cartão.
3. `sudo runuser -u agentes -- sh -c 'cat /var/lib/novasce-pedidos/*.json'` lê; numa conta de pessoa, sem `sudo`, não abre.
4. `journalctl -u novasce-pedidos -b`: só "em-dia, 1 esperando". O texto do pedido não aparece.
5. Como `agentes`, anotar uma sessão `rodando` com esse `pedido`: na página, "Teste um" passa da fila para Agora.
6. Pedir "Teste dois" e tirar da fila na página: em um minuto o arquivo sai.
7. `journalctl -b | grep -i "avc.*denied" | grep novasce`: nada.
8. Desligar com a linha de cima e arquivar os dois cartões de teste.
