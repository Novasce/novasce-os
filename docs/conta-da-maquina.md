# A conta da máquina que trabalha sozinha

Só no papel `autonoma`. A máquina tem nome, e-mail e alguém que cuida dela. O que ela grava no git sai no nome dela, e dá para tirar os acessos dela sem mexer nos de ninguém.

- **Conta de trabalho:** é a `agentes`, a que roda os agentes sem ninguém entrar. As contas das pessoas na mesma máquina não entram aqui: nada delas é lido nem mudado.
- **Nome:** é para as pessoas. O número é a máquina (o hostname, `novasce-autonoma-` e o começo do machine-id) e não muda. Por isso trocar o nome não perde registro, rede, arquivo nem sessão aberta.
- **Onde fica:** `/etc/novasce/conta-da-maquina.json`, que qualquer conta lê e só o ajudante grava.
- **Quem muda:** quem administra a máquina, pelo `pkexec` do `novasce-helper` (`conta-da-maquina gravar`, `acessos` e `tirar`). Nome e e-mail se conferem de novo no ajudante e seguem como argumento, sem shell.
- **Autor do git:** com nome e e-mail, os dois vão para o `user.name` e o `user.email` da conta `agentes`. Sem e-mail, a casa não inventa: o autor fica como estava, e os Ajustes avisam.
- **Se o git não grava:** o nome fica guardado, o Preparar segue até o fim e diz o que falta. A trava que uma queda de luz deixou (`.gitconfig.lock`) sai sozinha, só quando é de antes de a máquina ligar e não há git dos agentes de pé. A de um processo vivo nunca se apaga.

## O levantamento dos acessos

Lugar e dono de cada um, sem o valor de nenhum. `~` é `/var/lib/novasce-agentes`, a pasta da conta `agentes`.

| Acesso | Onde fica | De quem é hoje | Como se tira só desta máquina | Pode ser da máquina, sem conta nova nem custo? |
|---|---|---|---|---|
| Registro no Tenancy | `/var/lib/novasce/maquina.json`, só do root | Da máquina, desde que nasce | No Tenancy, em Máquinas | Já é |
| Autor do git | `~/.gitconfig` | De ninguém: a imagem não punha autor. Se alguém pôs o seu, dessa pessoa | `git config --global --unset-all` | Sim: é só nome e e-mail |
| GitHub: notas (as da casa) | `~/.ssh/github-brain`, chave só de leitura feita na máquina | Da máquina: a chave vale para um repositório, e não para uma conta | Nas Deploy keys do repositório | Já é |
| GitHub: agentes (o programa deles) | `~/.ssh/github-assistentes`, igual à de cima | Da máquina | Nas Deploy keys do repositório | Já é |
| Claude | `~/.claude/.credentials.json` | De quem entrou: o `claude auth status` diz o e-mail | `claude auth logout` | Não: uma assinatura só dela custa |
| Codex | `~/.codex/auth.json` | De quem entrou: o `codex login status` não diz quem | `codex logout` | Não: uma assinatura só dela custa |
| E-mail dos agentes | O endereço em `/etc/novasce/agentes-email`; a senha de aplicativo no cofre do programa dos agentes, em `~/assistentes/state` | Da caixa que foi ligada | Na conta do Google, apagando a senha de aplicativo | Só se a caixa já for dela |
| Google Drive | `~/.config/rclone/rclone.conf`, se alguém ligou. A imagem só liga o Drive na conta das pessoas | De quem ligou: o `rclone` não diz quem | `rclone config delete gdrive` | Não: pede uma conta do Google |
| Bitwarden | Em lugar nenhum. O aplicativo guarda por pessoa, e a conta `agentes` não o usa | De cada pessoa | Não há o que tirar | Não precisa: as senhas da casa ficam no Cofre do Tenancy |
| Tailscale | `/var/lib/tailscale`, só do root. Vem do Aurora, e esta casa não o configura | De quem ligou a máquina à rede, ou da casa, se ela tiver etiqueta | No painel do Tailscale | Sim, com uma etiqueta (`tag:`) no painel, na mesma conta |
| Entrar por SSH | `~/.ssh/authorized_keys` de cada pessoa. Esta casa não o configura | De cada pessoa. Na conta `agentes` ninguém entra (`nologin`) | Na pasta de cada pessoa, por ela | Não se aplica: é o acesso da pessoa à máquina |

## Como a tela decide de quem é

- **Desta máquina:** o acesso nasceu para ela (registro, chaves de leitura, etiqueta do Tailscale), ou entrou com o e-mail dela e se sabe quem cuida dela. Sem saber (sem rede, sem registro ou sem ninguém escolhido), o e-mail guardado como o dela pode ser o de uma pessoa, e a tela diz "Não sei".
- **De uma pessoa:** entrou com o e-mail de quem cuida dela.
- **Não sei:** todo o resto. Quando a ferramenta diz com que e-mail entrou, a tela mostra o e-mail, e quem administra reconhece.
- **Sem acesso:** não há nada guardado.

Saber disso pede a senha de administrador, porque a pasta da conta `agentes` é fechada. Por isso a lista só se confere no botão.

## Cuidados

- Tudo o que é da conta `agentes` roda como ela (`runuser`), sem o ambiente de quem pediu e com prazo de 20 segundos. Os programas moram na pasta dela: rodar um como root daria root a ela.
- O `/usr/bin/claude` e o `/usr/bin/codex` da imagem instalam o programa no primeiro uso. Conferir e tirar só chamam os de `~/.local/bin`, e só se existirem.
- Com os agentes numa rodada, a tela avisa antes do segundo toque que ela pode parar no meio. É aviso, e não trava: quem administra decide.
- Depois de tirar, o ajudante confere de novo. Se o acesso continua lá, a tela diz que não saiu.
- O Tailscale não sai por aqui: sem tela e sem ele, ninguém chega à máquina de longe.

## O que falta do lado do Tenancy

- **Mudar o nome por aqui:** nenhuma rota `/os/*` deixa a máquina trocar o próprio nome. No Tenancy ela continua com o número até alguém trocar na ficha, e os Ajustes dizem com que nome ela aparece lá.
- **O aviso a quem cuida dela:** quem recebe o aviso de sumiço é quem tem acesso às máquinas no Tenancy, e não quem cuida desta. É o que a frase do Preparar diz. Avisar quem cuida desta pede uma mudança lá.
