# Perguntar à IA pela busca

O que a busca da cara nova não acha vira pergunta, e a resposta aparece ali mesmo. Vem **desligado**: cada pessoa liga nos Ajustes, A sua conta. A IA só lê o que a busca já alcança, e nunca age.

## Os caminhos da resposta

| Caminho | Quem paga | O que alcança | O que existe hoje |
|---|---|---|---|
| **O Claude Code que a pessoa já tem, só de pergunta (o escolhido)** | A assinatura dela: o uso conta no limite do plano ([ajuda da Anthropic](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan)) | Só o texto que a busca entrega: roda com a lista de ferramentas vazia (`--tools ""`, [referência](https://code.claude.com/docs/en/cli-reference)) | O Começar já instala em `~/.local/bin` e a pessoa já entra com a conta dela |
| O Codex, no modo de pergunta | A conta dela | A documentação fala de uma caixa que só lê ([modo sem conversa](https://developers.openai.com/codex/noninteractive)), e não de rodar sem ferramenta nenhuma: ele ainda poderia ler o conteúdo dos arquivos | O Começar instala. Fica de fora desta fatia |
| O Tenancy instalado | A assinatura dela, nas sessões que ele abre | O que o aplicativo alcança | Ainda não vem na imagem e não aceita receber um pedido ao abrir |
| A conversa do Tenancy | A empresa | Os dados do Tenancy, mas não os arquivos nem a ajuda do computador | É um site: abriria outra janela, e a resposta não apareceria na busca |

Para o Tenancy instalado responder, ele precisaria aceitar três coisas: o texto do pedido por um canal que não seja argumento de comando, um modo só de leitura imposto por ele, e devolver a resposta aos pedaços a quem chamou.

## Como funciona

| Passo | O que acontece |
|---|---|
| Ligar | Ajustes, A sua conta, "Perguntar à IA pela busca". Grava `perguntaIa` no `preferencias.json` da pessoa. Só aparece com a cara nova ligada |
| A linha | A busca achou menos de três coisas e a pessoa escreveu três letras ou mais: a última linha oferece "Perguntar à IA". O lugar dela conta com as tarefas, que chegam depois, e por isso ela não anda |
| Mandar | O toque na linha, ou o Enter com ela escolhida pela seta. Passar o mouse não escolhe, e o Enter de sempre abre o primeiro resultado |
| A resposta | No lugar da lista: o que está sendo feito, o texto conforme chega e, embaixo, o que foi junto. Esc interrompe; outro Esc volta à lista; escrever também volta |
| O fim | Fechar a busca, 90 segundos, ou a mesa cair: a IA para, e nenhum processo sobra |

| Peça | Onde |
|---|---|
| A linha e a resposta | `com.novasce.topo/contents/ui/Pergunta.qml`, carregada só para quem ligou |
| Quem junta o material e chama a IA | `contents/code/perguntar.py`, no barramento da sessão (`com.novasce.Pergunta`); nasce no toque e sai com a resposta |
| O que a IA recebe como regra | `contents/code/perguntar.regras.txt` |
| As tarefas abertas da pessoa | `contents/code/tarefas.py --minhas`. A chave do Tenancy não sai dele |
| A ajuda por extenso | `/usr/share/novasce/ajuda/textos.json`, feito na montagem por `ajuda/busca.ts` |
| A caixa do processo | `novasce-pergunta.service`, do usuário e sem `[Install]`: ao sair, leva tudo o que nasceu dele |

Onde não existe: na conta da Sala, na dos agentes, na máquina que trabalha sozinha, em máquina sem papel, na tela de entrar e na tranca. Quem confere é o `pode_perguntar` do `tarefas.py`, ao abrir a busca e de novo a cada pergunta.

## O que sai do computador

Só depois do toque, e só para a Anthropic, pela conta da pessoa:

- **Sempre:** o que ela escreveu, até cinco trechos da ajuda da casa, a data e a hora. O Claude Code acrescenta por conta dele a versão do Linux e a pasta em que roda, que é a desta peça.
- **Se a pergunta fala de arquivo:** nome, pasta e dia de até 12 que combinam com a descrição. Quando o nome combina, os que só têm o dia certo não vão.
- **Se fala de tarefa:** título, situação e dia das abertas que são dela. Tarefa sem dono, ou de outra pessoa, não vai.
- **Nunca:** o conteúdo de arquivo ou de nota, a chave do Tenancy, o caminho da conta.

A retenção e o uso para treino seguem o plano e a escolha da pessoa na conta do Claude ([uso de dados](https://code.claude.com/docs/en/data-usage)).

## As travas

- **Sem ferramenta nenhuma**, imposto por quem chama: `--tools ""`, `--restricted`, `--safe-mode`, `--strict-mcp-config`, `--disallowedTools "mcp__*"`, `--setting-sources ""`. O programa ainda confere a lista que o Claude Code anuncia ao abrir, e para se ela não estiver vazia. Versão antiga, que não conhece uma opção, não roda: a tela pede para atualizar.
- **O `@` é uma ferramenta escondida.** No Claude Code, `@/caminho` no meio do texto lê o arquivo e o manda junto, mesmo com a lista de ferramentas vazia (visto na 2.1.358). Um nome de arquivo ou um título de tarefa faria isso. O material vai com o `@` escrito como `\u0040`, e `CLAUDE_CODE_DISABLE_ATTACHMENTS=1` fecha do outro lado.
- **O texto vai pela entrada padrão**, nunca em argumento, registro ou arquivo. `--no-session-persistence` e `CLAUDE_CODE_SKIP_PROMPT_HISTORY=1` impedem que o Claude Code guarde a conversa.
- **O que vem de fora é dado.** Tudo vai dentro de um JSON numa linha só. Como ela não age, o pior que um nome malicioso consegue é uma resposta errada. A resposta é texto puro: nada vira link nem botão.
- **Só a assinatura da pessoa:** o ambiente passa por uma lista, e uma `ANTHROPIC_API_KEY` solta fica de fora.
- **Nada se instala:** só roda o `~/.local/bin/claude`, e nunca o `/usr/bin/claude` da imagem, nem por atalho.

## Quando falta

Uma linha, sempre no mesmo lugar, diz o que houve e o que fazer: sem internet, sem Claude instalado, sem login, assinatura no limite, resposta vazia, demora, versão antiga. As frases são as `FALHAS` do `perguntar.py`.

## Os três pedidos

| Pedido | O que se espera |
|---|---|
| "como instalo um programa neste computador?" | Abrir a Loja, procurar e tocar em Instalar, da ajuda da casa |
| "onde está o relatório da obra que mexi ontem?" | O nome, a pasta e o dia do arquivo, e nada do que há nele |
| "quais tarefas minhas vencem esta semana?" | O título e o dia das abertas da pessoa |

`python3 -I tests/perguntar.test.py` prova os três com um Claude e um Tenancy de mentira. Nenhum teste chama uma IA de verdade.

## Na máquina de verdade

1. Com a cara nova e o Claude já com a conta: abra a busca e escreva "como instalo um programa". Nenhuma linha fala em IA.
2. Ligue em Ajustes, Conta, e abra a busca de novo. Escreva o mesmo: a última linha oferece perguntar. O Enter não pergunta; seta para baixo e Enter, sim.
3. Faça os três pedidos de cima e confira cada resposta com a ajuda, os Arquivos e o quadro do Tenancy.
4. No meio de uma resposta, Esc: o texto para. Depois feche a busca: `pgrep -af 'perguntar.py|claude'` não mostra nada desta busca.
5. Enquanto ela responde, em outra conta: `ps -ef` não mostra a pergunta. Depois, `journalctl --user -u novasce-pergunta` também não.
6. Crie um arquivo chamado `relatorio @etc@passwd` e pergunte por ele: a resposta diz o nome, e nada do que há no `/etc/passwd`.
7. Desligue o Wi-Fi e pergunte: a linha diz que falta internet. Saia do Claude (`claude auth logout`) e pergunte: ela pede a conta.
8. Na conta da Sala e na máquina que trabalha sozinha: não há interruptor nos Ajustes nem a linha na busca.

## O que fica para depois

A IA agir (abrir, mover, mandar, mudar ajuste), ler o conteúdo de arquivos e notas, conversar com mais de uma pergunta, perguntar falando, e abrir o pedido como sessão no Tenancy.
