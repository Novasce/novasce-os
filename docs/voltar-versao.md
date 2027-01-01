# Voltar à versão de antes

Em Ajustes, Atualização, quem administra a máquina volta à versão de antes com dois toques e a senha de administrador. Por baixo é o `bootc rollback`, pedido uma vez só pelo `novasce-helper`.

## Como o sistema se comporta

Lido no código do bootc (`37cc156`, 29/12/2026), do ostree (`0f8a717`), do rpm-ostree (`1c2f7d1`) e do uupd (`0e849b1`). O bootc guarda uma lista em ordem: a primeira é a que liga. "Em uso" é a que está ligada agora.

| Caso | A lista | O que o `bootc rollback` faz | Fonte |
|---|---|---|---|
| Só a versão em uso | `[em uso]` | recusa: "No rollback available". Nada muda | `deploy.rs`, `rollback` |
| Em uso e a de antes | `[em uso, antes]` | troca a ordem: `[antes, em uso]`. Vale ao reiniciar | `deploy.rs`, `rollback` |
| Em uso, a de antes e uma nova preparada | `[nova, em uso, antes]` | joga fora a preparada e troca a ordem das outras: `[antes, em uso]`. O `rpm-ostree rollback` recusaria este caso | `cli.rs`, ajuda do `Rollback`; `ostree-sysroot-deploy.c`, `removed_staged`; `rpmostreed-transaction-types.cxx` |
| Volta já pedida, sem reiniciar | `[antes, em uso]` | **desfaz o pedido**: "Reverting queued rollback state", e a lista volta a `[em uso, antes]` | `deploy.rs`, `reverting` |

- **"Já pedida" se lê da ordem:** a de antes está na frente da que está ligada (`status.rs`, `rollback_queued`). O ajudante lê a ordem antes de pedir, e com a volta já pedida não chama o bootc de novo. Só "Deixar como está" o chama outra vez, e só depois de ver que há pedido para desfazer.
- **O `/etc` é de cada versão, o `/var` é um só.** A volta não junta os dois `/etc`: a versão de antes liga com o `/etc` do jeito que estava da última vez (ajuda do `bootc rollback`). Sem cuidado, uma conta criada depois da atualização não entraria, e uma senha trocada voltaria a ser a antiga.
- **A busca automática desfaz a volta:** o `uupd` compara a versão ligada com a publicada e prepara a nova de novo no domingo (`drv/system/system.go`). O próprio bootc avisa disso na ajuda do comando.
