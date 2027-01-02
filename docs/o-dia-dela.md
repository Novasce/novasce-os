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
      "id": "1001-noite-3",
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

- **`id`:** o número da conta nesta máquina e o nome que quem roda a sessão deu. O mesmo `id` é a mesma sessão.
- **`estado`:** `rodando`, `espera` (parou esperando um sim), `terminou` ou `caiu`.
- **`comecouEm` e `mudouEm`:** segundos de 1970. `mudouEm` é quando ela chegou a este estado. Na que caiu vai `null`, porque ninguém viu a hora: vale a hora em que o Tenancy ficou sabendo.
- **`titulo`, `quem` e `resultado`:** uma linha, com teto de 120, 60 e 200 letras. `null` quando não há.
- **`pessoal`:** sessão do espaço pessoal de alguém. O título e o resultado dela não saem da máquina: vão como `null`, e a página diz "uma sessão pessoal de Ana".
- **Quantas:** até 60. As abertas primeiro, depois as que acabaram nas últimas 48 horas, da mais nova para a mais antiga.
- **Lista vazia** também vai: é como o Tenancy sabe que esta máquina conta o dia, e que hoje ele está vazio.
- **Nunca vai:** o texto do pedido, a conversa, caminho de arquivo nem saída de comando.
