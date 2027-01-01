# Voltar à versão de antes

Em Ajustes, Atualização, quem administra a máquina volta à versão de antes com dois toques e a senha de administrador. Por baixo é o `bootc rollback`, pedido uma vez só pelo `novasce-helper`.

## Como o sistema se comporta

Lido no código das versões que estão na imagem: bootc 1.17.1, rpm-ostree 2026.3 e uupd 1.5.10. O bootc mais novo (29/12/2026) se comporta igual. O bootc guarda uma lista em ordem: a primeira é a que liga. "Em uso" é a que está ligada agora.

| Caso | A lista | O que o `bootc rollback` faz | Fonte |
|---|---|---|---|
| Só a versão em uso | `[em uso]` | recusa: "No rollback available". Nada muda | `deploy.rs`, `rollback` |
| Em uso e a de antes | `[em uso, antes]` | troca a ordem: `[antes, em uso]`. Vale ao reiniciar | `deploy.rs`, `rollback` |
| Em uso, a de antes e uma nova preparada | `[nova, em uso, antes]` | joga fora a preparada e troca a ordem das outras: `[antes, em uso]`. O `rpm-ostree rollback` recusaria este caso | `cli.rs`, ajuda do `Rollback`; `ostree-sysroot-deploy.c`, `removed_staged`; `rpmostreed-transaction-types.cxx` |
| Volta já pedida, sem reiniciar | `[antes, em uso]` | **desfaz o pedido**: "Reverting queued rollback state", e a lista volta a `[em uso, antes]` | `deploy.rs`, `reverting` |

- **"Já pedida" se lê da ordem:** a de antes está na frente da que está ligada (`status.rs`, `rollback_queued`). O ajudante lê a ordem antes de pedir, e com a volta já pedida não chama o bootc de novo. Só "Deixar como está" o chama outra vez, e só depois de ver que há pedido para desfazer.
- **O `/etc` é de cada versão, o `/var` é um só.** A volta não junta os dois `/etc`: a versão de antes liga com o `/etc` do jeito que estava da última vez (ajuda do `bootc rollback`). Sem cuidado, uma conta criada depois da atualização não entraria, e uma senha trocada voltaria a ser a antiga. E levar as contas sem olhar qual das duas está em dia apagaria a conta dos dois lados: ver [Qual versão está com as contas em dia](#qual-versão-está-com-as-contas-em-dia).
- **A busca automática desfaz a volta:** o `uupd` compara a versão ligada com a publicada e prepara a nova de novo no domingo (`drv/system/system.go`). O próprio bootc avisa disso na ajuda do comando.

## O que a tela e o ajudante fazem

| Passo | Quem | O que acontece |
|---|---|---|
| Primeiro toque | `apps/ajustes/src/partes/Volta.tsx` | nada muda. Diz o que vai acontecer, o que muda junto e o que está aberto |
| Segundo toque | `novasce-ajustes/src/versao.rs` | confere de novo o que está aberto, pede ao ajudante e só então reinicia |
| O pedido | `novasce-helper versao voltar` (ou `ir`) | pelo `pkexec`: só `wheel`, na máquina e com a senha. Não recebe número de versão |
| Não reiniciou | `novasce-helper versao deixar` | desfaz o pedido, e a máquina continua como estava |
| Ao desligar | `novasce-versao-desligar.service` | com a troca pedida, leva as contas de novo: o que mudou entre o pedido e o reinício também vai |
| Ao ligar | `novasce-versao.service` | diz que versão está com as contas em dia, e mantém a busca segurada só na versão para onde se voltou. Se falhar, tenta de novo a cada 30 segundos, até 5 vezes |
| Antes de cada busca | `uupd.service.d/50-novasce-versao.conf` | a mesma conferência, com o prazo de 14 dias de quem não tem a quem lembrar |

- **O que impede o segundo toque:** outra conta aberta, os agentes numa rodada, um arquivo subindo para a nuvem, ou `claude`, `codex` ou `gemini` abertos num terminal desta conta. A tela lê de novo a cada 3 segundos.
- **Busca em andamento** (`uupd.service` rodando): o ajudante recusa, porque a versão que ela prepara passaria na frente do pedido.
- **A pessoa cancela a saída** (um programa pediu para salvar): a troca fica pedida, e a tela diz isso com os mesmos dois botões.

## Qual versão está com as contas em dia

A versão que ligou por fora dos Ajustes (`sudo bootc rollback` ou o menu de ligar) está com as contas e as senhas da última vez em que foi usada. Levar as dela por cima das novas apagaria conta, traria a senha velha de volta e deixaria o número e os arquivos da conta apagada para a próxima que nascesse.

`/var/lib/novasce-versao/contas.json` diz qual versão está em dia e guarda um resumo das contas de cada uma (um número, do qual não se volta às contas nem às senhas). Fica no `/var`, que as duas leem, e não depende da busca: continua valendo depois de "Voltar a buscar". Com o resumo se sabe que alguém mexeu na outra versão sem ninguém anotar.

| Como a máquina chegou na versão ligada | Quem fica em dia | Ir para a outra pelos Ajustes |
|---|---|---|
| Pelos Ajustes | a ligada: as contas vieram junto | leva as contas |
| Por uma atualização | a ligada: nasceu da que estava em uso | leva as contas |
| Por fora (terminal ou menu de ligar) | a outra, a mesma de antes | **não leva nada**, e a tela diz o que houve e que contas valem |
| Pelos Ajustes, mas a luz caiu antes do reinício e algo mudou nesse meio | a outra | não leva nada |
| Por fora, saindo de uma versão que recebeu as contas pelos Ajustes e depois mudou (a que não tem esta tela, ou em que a conferência falhou) | a outra, que tem tudo o que há aqui e mais | não leva nada |
| De volta à que está em dia, e a outra mudou por conta própria | a ligada | leva as contas, e a tela diz antes do segundo toque que conta sai e que senha volta |
| Sem marca nenhuma (o primeiro uso) | a mais nova, se a outra não tem conta ou senha que falta nela. Senão, a outra | só leva se estiver em dia |

- **Por que levar de novo ao desligar, e não só avisar:** o aviso depende de alguém ler, e a janela já está fechando. Levar de novo não pede nada a ninguém. Se a luz cair no meio, a conferência ao ligar vê que falta algo e não copia nada por cima.
- **Se a conferência de antes da busca falhar,** a busca segue: um defeito nosso não pode deixar as máquinas sem atualização de segurança para sempre.
- **A primeira volta de cada máquina** vai para uma versão que ainda não tem esta tela. Para sair dela com as contas, é esperar a busca, que volta em 14 dias. Pelo menu de ligar se chega à nova, mas com as contas de antes, e a tela diz isso.
- **Numa atualização comum,** a versão nova fica em dia se nasceu com as mesmas contas e senhas. Os grupos não entram nessa conta, porque o `aurora-groups.service` pode mudar os de uma pessoa antes da conferência.
- **Conta criada na versão que ligou por fora** fica só nela, e o número dela pode ser o mesmo de outra conta da versão em dia. Antes de criar conta, ir para a versão em dia.

## A busca automática segurada

Depois da volta, a busca por versão nova do **sistema** para até alguém que administra decidir. Os aplicativos do Flatpak seguem se atualizando.

- **Por que segurar tudo, e não só aquela versão:** sai versão nova todo sábado, com ou sem conserto. Segurar só o número de que se fugiu traria o mesmo defeito uma semana depois, com outro número, na primeira vez que a máquina fosse desligada.
- **Como:** o ajudante copia a configuração do `uupd` para `/etc/uupd/config.json` com `modules.system.disable` ligado e guarda a de antes em `/etc/uupd/novasce-segura.json`. De que versão se saiu, e desde quando, fica em `/var/lib/novasce-versao/segura.json`, que as duas versões leem.
- **Quem chega à versão de antes por fora dos Ajustes:** "Deixar como está" também segura a busca, senão no domingo a nova voltaria. E quando a outra versão tem conta que falta na ligada (ou senha, se a em dia é ela), a busca se segura sozinha ao ligar, e a tela diz por quê: a versão que ela traria nasceria sem essa conta e tomaria o lugar da única que a tem.
- **Como solta:** "Ir para a nova", "Voltar a buscar", ou qualquer outra versão instalada à mão. Nos três, o `/etc/uupd` volta como era. Com as contas em dia na outra versão, "Voltar a buscar" fica com as daqui, e a tela diz isso antes.
- **Depois de 14 dias, na máquina de uma pessoa,** a tela muda de tom e a barra avisa, de novo a cada 7.
- **Na Sala e na máquina que trabalha sozinha** ninguém veria o aviso: passados 14 dias, a busca se solta sozinha, na primeira que houver, no domingo. A exceção é haver conta ou senha que só existe na outra versão: aí ela espera alguém decidir, sem prazo, porque soltar apagaria a conta. Na conta da Sala ninguém vê isso: o lembrete só aparece para quem entra com a própria conta.
- **A versão de antes ainda não tem esta tela** (só na primeira vez): a busca se solta sozinha depois de 14 dias, por um complemento do `uupd.service` que o ajudante deixa no `/etc` dela. A tela avisa antes.
- `sudo uupd` e `ujust update` também respeitam a busca segurada. `sudo bootc upgrade` não.

## O que fica e o que muda

| O quê | Na volta e na ida |
|---|---|
| Arquivos das pessoas, aplicativos do Flatpak, registro da máquina no Tenancy, tudo do `/var` | um só para as duas versões: não muda |
| Contas, senhas e grupos; redes guardadas; nome e e-mail da máquina; papel, entrada automática, sono, tranca, agentes e o `sem-coletor` | moram no `/etc`. Da versão em dia, o ajudante leva os de agora para o outro lado, com dono, permissão e marca do SELinux. O que foi apagado aqui sai de lá |
| `/etc/novasce/config.toml` e `apps.toml` | ficam os de cada versão: uma chave que só a nova conhece faria a de antes recusar o arquivo |
| O resto do `/etc` (impressora, fuso, ajuste feito à mão) | fica o de cada versão, como estava da última vez |

- **O que a nova deixa no `/var` e pode estranhar a de antes:** a configuração do KDE nas contas, que um Plasma mais novo pode ter convertido. Os arquivos de estado da casa são lidos com folga: campo desconhecido é ignorado.
- **A cara nova da mesa, com a versão de antes sem ela:** o ajudante desliga a tela de entrar da cara nova e a mesa de cada conta, rodando o `novasce-cara desligar` como a própria conta. Conta fechada também: o comando só devolve os arquivos dela, e a mesa de antes aparece na próxima entrada. A de quem pediu está aberta, e é a própria sessão que a desliga antes de reiniciar. Se uma não desligar, a volta se desfaz e a tela diz qual conta. Na ida ela não liga de novo sozinha.
- **Os dois lados têm a cara nova:** nada se desliga. A vigia do `novasce-cara` refaz a mesa se o desenho for outro.

## Provar

- `cargo test -p novasce-helper versao` roda os casos com um bootc de mentira que se comporta como o de verdade, inclusive desfazendo a volta pedida de novo.
- `sudo bash tests/volta-vm.sh` vai e volta numa máquina virtual, pelos Ajustes, pelo terminal e pelo menu de ligar, com a imagem publicada, o bootc, o uupd e o SELinux de verdade. Leva uns 45 minutos num runner do GitHub e não roda sozinho no CI.
- Ver no navegador: `?parte=atualizacao&volta=antes` e as outras cenas do alto de `ponte-falsa.ts`.

## Na máquina de verdade

1. Numa máquina que já atualizou uma vez com esta tela, criar uma conta e guardar uma rede nova.
2. Ajustes, Atualização, **Voltar**: o texto muda no mesmo lugar e nada reinicia. Tocar em **Deixar como está**.
3. **Voltar**, **Voltar e reiniciar** e a senha: a máquina reinicia na versão de antes.
4. Entrar na conta nova, com a senha dela, e ver a rede conectada.
5. Ajustes, Atualização: "De volta à anterior", há quantos dias, e o botão **Ir para a nova**.
6. **Ir para a nova**, **Ir e reiniciar**: a conta e a rede continuam lá.
7. Numa conta sem administrador: nenhum botão, e a linha diz por quê.
8. **Se a tela não abrir:** desligar no botão, ligar e, no menu de ligar (Esc ou Shift), escolher a outra versão. Dentro dela, Ajustes mostra a troca pedida e diz que contas valem: **Deixar como está** fica nela e segura a busca.
