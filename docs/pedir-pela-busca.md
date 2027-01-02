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
