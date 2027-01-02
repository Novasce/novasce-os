# O dia dela

O que a máquina que trabalha sozinha está fazendo, o que já fez, quem mandou e o que espera um sim, para ler pelo celular numa página do Tenancy. Vale também para a sede, que roda os mesmos agentes.

## O que ela já mandava, e o que faltava

| | Já mandava | Faltava |
|---|---|---|
| De minuto em minuto (`POST /os/machine/sessoes`) | a saúde e uma sessão genérica, "Agentes", só com `trabalhando` | o título de cada sessão, quem mandou, desde quando |
| Uma vez por dia (`POST /os/machine/heartbeat`) | versão, disco, Secure Boot e se os agentes estão numa rodada | |
| O que terminou, parou ou caiu | nada: a foto só diz o agora, e a seguinte a apaga | a hora e uma linha de resultado |

Essas duas rotas não mudam. O dia vai numa rota nova, no mesmo minuto da foto e com o mesmo token.

## O contrato: `POST /os/machine/dia`

Com o token da máquina. Responde `204`. A máquina manda a lista inteira a cada vez, e mandar de novo não duplica.

```json
{
  "sessoes": [
    {
      "id": "1001-9f2c41d07ab35e18",
      "titulo": "Conferir os textos da ajuda",
      "quem": "Ana",
      "pessoal": false,
      "estado": "terminou",
      "comecouEm": 1798858800,
      "mudouEm": 1798862400,
      "resultado": "12 textos conferidos, 2 pedem revisão"
    }
  ]
}
```

- **`id`:** o número da conta nesta máquina e uma impressão do nome que quem roda a sessão deu, porque o nome pode dizer do que se trata. O mesmo `id` é a mesma sessão; o nome usado de novo noutro dia ganha outro.
- **`estado`:** `rodando`, `espera` (parou esperando um sim), `terminou` ou `caiu`.
- **`comecouEm` e `mudouEm`:** segundos de 1970. `mudouEm` é quando ela chegou a este estado. Na que caiu vai `null`, porque ninguém viu a hora: vale a hora em que o Tenancy ficou sabendo.
- **`pedido`** (opcional): o id do cartão da fila que a sessão faz ([pedir algo a ela](pedir-algo-a-ela.md)). Sem pedido, o campo não vai. Na pessoal, nunca.
- **`titulo`, `quem` e `resultado`:** uma linha, com teto de 120, 60 e 200 letras. `null` quando não há. Os três passam pela mesma limpeza, aqui e de novo no Tenancy.
- **`pessoal`:** sessão do espaço pessoal de alguém. O título e o resultado dela não saem da máquina: vão como `null`, e a página diz "uma sessão pessoal de Ana".
- **Quantas:** até 60. As abertas primeiro, depois as que acabaram nos últimos 7 dias, da mais nova para a mais antiga. Passando de 60, as contas da máquina dividem o lugar.
- **Sessões demais:** o Tenancy guarda até 200 sessões novas de cada máquina em 24 horas. O que passa disso é recusado com `422`; as que ele já tinha continuam a mudar de estado, e nada do que está guardado sai.
- **Lista vazia** também vai: é como o Tenancy sabe que esta máquina conta o dia, e que hoje ele está vazio.
- **Nunca vai:** o texto do pedido, a conversa, caminho de arquivo nem saída de comando.

## Como uma sessão entra no dia

A máquina não adivinha: quem roda a sessão anota, com `novasce-sinal dia`. O JSON vai pela entrada padrão, porque a linha de comando aparece para qualquer conta.

```bash
echo '{"id":"noite-3","estado":"rodando","titulo":"Conferir os textos da ajuda","quem":"Ana","pessoal":false,"processo":'$$'}' | novasce-sinal dia
echo '{"id":"noite-3","estado":"espera"}' | novasce-sinal dia
echo '{"id":"noite-3","estado":"terminou","resultado":"12 textos conferidos, 2 pedem revisão"}' | novasce-sinal dia
```

- **Só `id` e `estado` são obrigatórios.** O que não vier fica como estava. Os estados são `rodando`, `espera`, `terminou` e `caiu`.
- **`pessoal`:** quem não diz é tratado como pessoal. O esquecimento esconde o título, nunca mostra. Título novo sem dizer de novo também.
- **`processo`:** o número de quem roda a sessão do começo ao fim (o do script, e não o de um passo dele). Com ele, a que morre sem avisar aparece como caída. Sem ele, só se sabe quando a máquina religa. A que espera um sim não cai: continua esperando.
- **Usar o mesmo `id` outra vez**, depois que a sessão acabou ou caiu, começa outra do zero: a hora, o título e o `pessoal`.
- **`pedido`:** o id que veio na fila, uma vez só. Qualquer outro texto é recusado.
- **Campo que não existe é recusado**, para o texto do pedido não ir por engano.
- **Numa fila com `set -e`,** pôr `|| true` no fim: uma anotação que falha não para a sessão.
- **Na máquina de uma pessoa** não anota nada e sai bem.

A fila que roda de noite não vem nesta imagem, e ainda não chama estas linhas. Até lá a lista vai vazia, e a página diz que nenhuma sessão desta máquina chegou.

## Onde fica, e quem lê

- `/var/lib/novasce-dia`, um arquivo por sessão. Cada conta escreve os dela; nenhuma lista a pasta nem lê o de outra, e anotar não segue atalho. Quem lê tudo é o sinal. O que ninguém mexe há 30 dias sai.
- O número no nome do arquivo não prova nada: qualquer conta pode criar um arquivo com o número de outra. Vale o dono do arquivo aberto. O que não é da conta do número, e o que não é um arquivo comum (atalho, cano, pasta), é ignorado antes de qualquer conta.
- Se outra conta já ocupou o nome, a anotação vai para o seguinte (`1001-noite-3~1.json`), até 256 nomes por sessão. Com todos ocupados, o comando recusa e diz por quê.
- O título da sessão pessoal não chega nem a esse arquivo.
- O texto é de uma IA, e vale como texto de fora: uma linha, com teto, sem letra invisível. O que parece caminho, endereço, e-mail ou chave vira `(caminho)`, `(endereço)`, `(e-mail)` ou `(oculto)`. É uma rede de segurança: quem escreve o título é que não deve pôr isso nele.
- Quem confere é a saída, e não só a entrada: um arquivo escrito à mão passa pela mesma regra.

## Se não aparece

```bash
cat /run/novasce-sinal-minuto/estado.json
```

| `dia` | O que é |
|---|---|
| `mandando` | foi, mesmo vazio |
| `ainda-nao` | nenhuma foto saiu desde que o serviço ligou |
| `tenancy-sem-a-pagina` | o Tenancy no ar ainda não tem a rota; tenta de dez em dez minutos |
| `recusado` | o Tenancy não aceitou a lista, ou parte dela (sessões demais em 24 horas); tenta de dez em dez minutos |
| `sem-resposta` | tenta no minuto seguinte |

Com o `/etc/novasce/sem-coletor`, o serviço não roda e o dia não vai. A página separa os três motivos de estar vazia: a versão ainda não conta, a máquina manda sinal e o dia não chegou (é o caso do `sem-coletor`, com o programa instalado à mão mandando a foto), e a máquina não manda sinal.

## A prova na máquina

1. `ls /etc/novasce/sem-coletor`: não pode existir. Se existir, ver [sumiu ou travou](sumiu-ou-travou.md) antes.
2. `cat /run/novasce-sinal-minuto/estado.json`: `dia` diz `mandando`.
3. Na conta `agentes` (`sudo runuser -u agentes -- bash`), anotar "Teste um" como `rodando`, com `"processo":'$$'`. Em um minuto ela está em Agora, no celular.
4. Anotar `espera`: ela sobe para o alto. Anotar `terminou` com um resultado: desce para Hoje.
5. Noutra conta, anotar "Teste dois" com `"pessoal":true`: a página diz "uma sessão pessoal de" e o nome, sem o título.
6. Anotar "Teste três" como `rodando` com o processo, e fechar esse terminal: em um minuto, "caiu".
7. Reiniciar com uma `espera` aberta: ela continua no alto.
8. `journalctl -b | grep -i "avc.*denied" | grep novasce`: nada. Apagar os testes: `sudo sh -c 'rm /var/lib/novasce-dia/*'`. Da página eles saem em dois dias.
