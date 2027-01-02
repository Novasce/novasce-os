# Novasce OS: regras para quem escreve código aqui

Vale para Claude, Codex, agy e para quem escreve à mão. O `CLAUDE.md` só importa este arquivo. O que o sistema é, para quem serve e os comandos do dia a dia da máquina estão no [README](README.md); aqui fica o que é preciso para mexer neste código.

**Repositório e imagem são públicos.** Nenhum segredo, chave privada, token, senha de Wi-Fi, dado de pessoa ou caminho de máquina entra em arquivo, teste, fixture, log ou commit.

## O que é e com quem conversa

- Imagem bootc sobre o Aurora (Fedora, KDE Plasma, Universal Blue). Uma receita (`Containerfile`), duas imagens: `ghcr.io/novasce/novasce-os:stable-nvidia` (base `aurora-nvidia-open:stable`) e `:stable-padrao` (base `aurora:stable`).
- Conversa com a API do Tenancy pelas rotas `/os/*` (`rust/crates/novasce-core/src/tenancy.rs`, tipos em `contrato.rs`; endereços em `system_files/usr/share/novasce/config.toml`), com o GitHub (Device Flow do Começar), o Google Drive (rclone), o Flathub e o GHCR.
- Pastas: `build_files/` (um script por assunto), `cara-nova/` (shaders, ícones e pacote da cara nova da mesa; ler `docs/cara-nova.md` antes de mexer nela), `system_files/` (copiado para `/`), `marca/`, `rust/` (workspace dos serviços), `apps/` (sete apps Tauri 2: `preparar`, `comecar`, `ajuda`, `voz`, `sede`, `ajustes`, `nuvem`), `ui/` (tokens e componentes React), `ajuda/` (fonte única da ajuda e do guia), `notas/`, `instalador/` (o ISO gerado na própria máquina), `tests/`.
- Papéis, em `/etc/novasce/papel`: `sede` (TV, conta Sede sozinha, agentes), `notebook` (de uma pessoa) e `autonoma` (na tela, "Trabalha sozinha": agentes, sem TV, sem dormir e sem entrada automática). O tipo é o `Papel` de `novasce-core/src/contrato.rs`; o que cada um liga se confere em `novasce-helper/tests/unidades.rs`.
- Crates de `rust/crates/`: `novasce-core` (config, contrato, token, leituras do sistema), `novasce-sinal` (o sinal do dia e, na sede e na `autonoma`, o de minuto em minuto; ler `docs/sumiu-ou-travou.md`; e o dia dela), `novasce-helper` (root pelo pkexec), `novasce-sinal-local` (root por socket), `novasce-casa` (peças comuns), `novasce-chamados`, `novasce-comecar`, `novasce-sincronizar` (o brain, os Documentos e a escolha entre versões; ler `docs/nuvem.md`), `novasce-voz`, `novasce-camada` (janela em layer-shell), `novasce-barra`, `novasce-sede`, `novasce-ajustes` (o que os Ajustes leem e mudam, sem root; ler `docs/ajustes.md`; a rede do Preparar é a dele), `novasce-preparo` (em que pergunta o Preparar estava e a conversa com o ajudante), `novasce-internet` (diz se há internet e desde quando falta; ler `docs/sem-internet.md`).
- A Loja e as Senhas são telas da `apps/ajuda`; o que a Loja instala é a lista do `apps.toml` da imagem (`docs/loja-e-senhas.md`).
- O Tenancy como programa (`com.novasce.Tenancy`) tem as portas prontas e ainda não vem na imagem; como se liga e o Meu dia de manhã estão em `docs/tenancy-instalado.md`.
- `docs/roteiro-sede.md` é o teste na máquina, passo a passo. `docs/m3-interface-m1.md` é retrato de 23/10/2026, não estado.

## O portão local: o PR se prova aqui e no CI

1. Shell (roda no macOS e no Linux, em segundos): `shellcheck build_files/*.sh tests/*.sh .github/scripts/*.sh instalador/*.sh cara-nova/*.sh system_files/usr/libexec/novasce/* system_files/usr/bin/novasce-primeiro-uso`, `bash tests/versao.test.sh`, `python3 -I tests/cara.test.py`, `python3 -I tests/avisos.test.py`, `node --test tests/ao-lado.test.js` e `bash tests/instalador.test.sh`. Sem o `ksvalidator`, o teste do instalador pula a validação do kickstart; para ela, um venv com `pykickstart==3.78`, como no `checks.yml`.
2. Rust: `cd rust && cargo fmt --all -- --check`, depois `cargo test -p <crate> --locked` e `cargo clippy -p <crate> --all-targets --locked -- -D warnings` do que mudou. No macOS, o que é só do Linux (`ksni`, `zbus`, `keyring`, Wayland, `nix`, GTK) fica fora pelo `cfg(target_os = "linux")`: a lógica compila e testa, o resto só o CI confere.
3. Web: `npm ci` na raiz uma vez; depois `npm run typecheck -w <pasta>` e `npm test -w <pasta>` (`ui`, `ajuda`, `apps/preparar`, `apps/comecar`, `apps/ajuda`, `apps/voz`, `apps/sede`, `apps/ajustes`, `apps/nuvem`). Sem `-w`, roda todos.
4. Texto de tela: `npm run guia -w ajuda -- --versao v1 --data 01/01/2026` e o grep do `checks.yml`, que não pode achar nada: `grep -rn $'\xe2\x80\x94' apps/*/src ajuda/conteudo ajuda/guia system_files/usr/share/novasce`.
5. Mexeu em tela do Preparar, do Começar, da Ajuda, da Voz, dos Ajustes ou da Nuvem: `cd tests/geometria && npm install && npx playwright install chromium && npx playwright test` (sobe seis apps: Começar, Ajuda, Ajustes e Nuvem com `VITE_PONTE=falsa`, Preparar e Voz com um Tauri de mentira no `estados.spec.ts`). Pesa: rode sozinho.
6. Mexeu em `notas/versoes.json`: `cd rust && cargo test -p novasce-core` lê o arquivo do repositório.

- **Só no CI (Linux x86_64):** os apps Tauri (`npm run build -w apps/<app>` e `cargo test --locked --manifest-path apps/<app>/src-tauri/Cargo.toml`, com as bibliotecas listadas no `checks.yml`), o clippy com o código do Linux, a montagem das duas imagens e as conferências `tests/imagem.sh` e `tests/imagem-m3.sh`, que rodam dentro da imagem montada.
- **Só na máquina:** boot, login, Sala, TPM, atualização e volta de versão. O roteiro marca com **[só na máquina]**.
- Em máquina de 8 GB, um comando pesado por vez (cargo, vitest, Playwright). Worktree novo nasce sem `node_modules` e sem `rust/target` (o do workspace chega a uns 3 GB).
- Verde se declara lendo a saída inteira ou o código do próprio comando: `| tail` devolve o código do `tail`.
- Prova no PR: o que rodou no portão, com o número de testes, o resultado do `checks` e do `build` e, se mexeu em tela, poucas fotos. Sem GIF nem filme.

## CI e publicação

- **Estado em 17/11/2026: `build` e `checks` ligados.** O CI é o único lugar onde a imagem monta, se confere, se publica e se assina. Com o `build` desligado, nenhuma versão sai, nem a semanal. Ligar, desligar ou rodar à mão (`gh workflow run build.yml -R Novasce/novasce-os`) é de quem administra o repositório.
- `checks.yml` (todo PR e push na `main`): `shell` (shellcheck, versão, instalador), `rust` (fmt, clippy `-D warnings`, testes), `web` (tipos e testes), `preparar-tauri`, `m3-tauri` (Começar, Ajuda, Voz, Sede, Ajustes e Nuvem) e `m3-extra` (guia, travessão, geometria).
- `instalador.yml` (só em PR que mexe no instalador): roda o `gerar.sh` contra a imagem publicada, até o manifesto nas duas variantes e o ISO inteiro na padrão. Não publica nem guarda o ISO.
- `build.yml` em PR: monta as duas imagens e roda as conferências, sem publicar. Em push na `main`, no sábado às 06:00 UTC (pega o Aurora novo da semana) ou à mão: monta, confere, publica `stable-<variante>` e `AAAA.MM.DD.N-<variante>` no GHCR, assina pelo digest e confere a assinatura com o `cosign.pub` da raiz.
- A versão sai de `.github/scripts/proxima-versao.sh`: lê as tags do GHCR e soma 1 ao N do dia (UTC).
- Push que só muda `**/*.md`, `docs/`, `notas/` ou `instalador/` não monta imagem (`paths-ignore`); PR monta sempre.
- `cancel-in-progress`: dois merges seguidos, o build do primeiro é cancelado e sai uma versão só com os dois.
- A publicação leva uns 40 minutos depois do merge. Teste na máquina começa com a versão já publicada e lida no GHCR (roteiro, item 0.4).
- Na máquina, o `uupd` busca a imagem no domingo às 04:00 e a deixa `staged`; nada reinicia sozinho. `sudo bootc rollback` e reiniciar volta uma versão.

### Notas de versão

- `notas/versoes.json` (esquema em `notas/versoes.schema.json`): uma entrada por versão que merece aviso, com `versao` igual à publicada, `tipo` (`importante` ou `opcional`), `linha` e `custo` de 1 a 140 caracteres, sem travessão.
- A barra lê as notas da `main` no GitHub (`novasce-casa/src/config_casa.rs`) e, sem rede, a cópia da imagem. Por isso a nota entra depois que o build publica a versão, num PR só de `notas/`, que não monta imagem. As Novidades da Ajuda leem só a cópia da imagem: lá a nota aparece na montagem seguinte.
- Versão sem nota avisa "Correções e melhorias" como opcional. Uma entrada fora do formato derruba o arquivo inteiro e a barra cai na cópia da imagem.

## Armadilhas

### Imagem e montagem
- `ID=aurora` fica no `os-release`: o `ujust` e as ferramentas da base dependem dele. Só nome, versão e logo mudam (`build_files/10-marca.sh`).
- A política de assinatura se mescla, não se troca: `ghcr.io/ublue-os` continua confiável e o padrão segue `reject` (`50-assinatura.sh`, conferido em `tests/imagem.sh`).
- Desde 28/11/2026 o Aurora traz a política de contêiner só em `/usr/share/containers/policy.json`; a mescla parte do que houver e grava sempre em `/etc/containers/policy.json`, que vale antes e é o único que as versões antigas do rpm-ostree e do bootc leem. Foi o que parou os builds de 28/11 a 12/12 (PR #13).
- Sem `cosign.pub` na raiz a montagem para: a imagem leva a chave pública para conferir as próximas.
- Assinatura no formato antigo de propósito (`--new-bundle-format=false --use-signing-config=false`): é o que o rpm-ostree e o containers/image conferem hoje.
- Chave de assinatura com senha precisa do `COSIGN_PASSWORD` no passo Assinar; sem ele, "decryption failed" com a imagem já publicada sem assinatura, que as máquinas recusam.
- Trocar a chave de assinatura tranca as máquinas na versão em uso (elas conferem a imagem nova com a chave da imagem atual): só com um plano de transição.
- `build_files/conferir-aurora.sh` para a montagem quando o Aurora muda um caminho que a casa substitui: o build de sábado pode quebrar sem código novo, e as máquinas seguem na versão anterior.
- No estágio `apps`, `/root` aponta para `/var/roothome`, que não existe na montagem: o `Containerfile` cria a pasta, senão cargo e npm não têm casa.
- `grep -q` num pipe com `pipefail` faz quem escreve antes morrer de SIGPIPE (141): nos scripts de montagem, `grep ... >/dev/null`.
- Esquema de cor copiado do Breeze traz os `Name[xx]` traduzidos: sem apagar, em português ele aparece como um segundo Breeze (`30-kde.sh`).
- O layout do painel e os padrões do look-and-feel só valem para conta nova. Conta que já existia muda por script em `system_files/usr/share/plasma/shells/org.kde.plasma.desktop/contents/updates/`, que o Plasma roda uma vez por conta.
- Os apps Tauri têm `[workspace]` e `Cargo.lock` próprios, e tudo compila com `--locked`: mexeu em dependência de um crate de `rust/crates/` que um app usa, o lock do app muda no mesmo PR (`cargo metadata --manifest-path apps/<app>/src-tauri/Cargo.toml >/dev/null` atualiza sem compilar).
- Clippy limpo no macOS não garante clippy limpo no CI: lá entra o código atrás de `cfg(target_os = "linux")`.

### Máquina e sessão
- Entrada automática sem `Relogin=true`: com ele, o Trocar usuário entrava de novo na Sede em vez de mostrar o login. Quem devolve a Sede é a guarda (`novasce-sede-guarda`).
- A tela de login do Plasma não tem lista de contas escondidas: só some quem tem shell `nologin` ou `false`, e a entrada automática não olha o shell (`novasce-helper/src/acoes.rs`).
- **O plasmalogin lê TODO arquivo de `/etc/plasmalogin.conf.d`, com qualquer final no nome:** renomear para `.desligado` não desliga, e a entrada automática volta (medido em máquina de verdade). O arquivo sai da pasta. Quem faz é o `novasce-helper trocar-papel`, que guarda o de antes em `/var/lib/novasce/troca-de-papel.json` (teste em `novasce-helper/src/troca.rs`).
- O fundo da tela de login vai no `/etc/plasmalogin.conf`: qualquer `plasmalogin.conf.d` perde para o `defaults.conf` do pacote (medido no Plasma 6.8.4). E o `rsvg-convert` só abre imagem que está na pasta do SVG: de fora, ela some sem erro.
- Escolher no Trocar usuário uma sessão aberta pela entrada automática abre uma segunda sessão, que trava: voltar é ativar a que existe (`novasce-voltar-a-sede`, o mesmo `ativar` da tranca).
- Conta nova nasce com a senha que a pessoa digitou: senha vazia vencida (`passwd -d` e `chage -d 0`) não passa pela tela de login do Plasma.
- O Chrome do Flatpak não abre `file:///usr/share`: página local vai para `~/.var/app/<app>/` (`system_files/usr/libexec/novasce/sala`). Em quiosque, `--password-store=basic`, senão a carteira do KDE abre por cima.
- **O `flatpak preinstall` sem rede sai com 0 e não instala nada:** quem ligou sem rede ficava sem os aplicativos da casa até ligar de novo. Quem refaz o pedido é o `novasce-aplicativos.service`. E o Flatpak lê cada `.flatpakrepo` da imagem uma vez só por máquina: mudar a chave ou o endereço no arquivo não muda quem já o leu.
- A receita do TPM no Aurora é `ujust toggle-tpm2`; o nome antigo sumiu (`tests/imagem.sh` confere).
- **Wi-Fi conectado pelo ícone do KDE nasce só da conta:** a conta do dia não tem `wheel`, e desde o NetworkManager 1.56 só o `wheel` grava rede do sistema. A senha fica na carteira e a máquina sobe sem rede até alguém entrar. Quem resolve é a barra (`novasce-barra/src/rede.rs`, lê a senha) com o `novasce-sinal-local` (`src/rede.rs`, root, confere o dono e grava um perfil novo). Não liberar o `settings.modify.system` no polkit: rede do sistema pode apontar para arquivo que a conta não lê.
- **O Preparar volta à mesma pergunta:** `~/.local/state/novasce/preparar.json` anota a pergunta, e o que já foi feito se confere na máquina (papel, registro, contas), porque a queda pode vir entre fazer e anotar (`novasce-preparo/src/andamento.rs`). Passo novo precisa poder se repetir. Escolher o papel de novo cancela o código pedido antes, e outro papel tira o registro da máquina que ainda não ficou pronta (`definir_papel`). Conta interrompida fica em `/etc/novasce/conta-nascendo` até terminar.
- **A senha de administrador do pkexec vale 5 minutos e o código do registro, 10:** o que precisa seguir sozinho fica dentro da mesma chamada do ajudante.
- **A conta da máquina que trabalha sozinha é a `agentes`** (`docs/conta-da-maquina.md`): o que é dela roda como ela pelo `runuser`, nunca como root, porque os programas moram na pasta dela. O nome não mexe no hostname, e conferir um acesso só diz se ele existe, nunca o valor.
- **Pedido de ajuda não repete nem some:** o `POST /os/tickets` não reconhece pedido repetido. Todo pedido entra na fila antes de sair, e resposta perdida se confere em `/os/tickets/mine` antes de mandar de novo (`novasce-chamados/src/pedido.rs`, testes em `entrega.rs`). Só o `ticketId` confirma. O que vai junto (`dados_maquina.rs`) é o que a tela diz: campo novo muda também a frase.
- **Ninguém confere a internet por conta própria:** a hora da queda e o aviso da volta vêm do `novasce-internet`. Só se para de tentar sem rede nenhuma (`sem_rede`); com rede ligada e sem resposta o trabalho segue, porque o sistema confere um endereço só e a rede pode barrar esse (`docs/sem-internet.md`).
- **O sinal de minuto em minuto muda a régua do Tenancy:** a máquina que o manda passa por sumida em dez minutos, e não no dia seguinte. Parar o serviço vira um aviso de queda. O nome de estado de sessão que o Tenancy não conhece some sem erro: só entra um conferido no código de lá (`EstadoDaSessao`). E nada ali usa `agentes_ociosos`, que pega a trava por um instante e faria uma rodada não rodar: quem olha é `rodada_em_andamento`.
- **O dia dela só diz o que a sessão anotou** (`novasce-sinal dia`). O título da pessoal não sai da máquina, e quem não diz se é pessoal é tratado como pessoal. A pasta é de todas as contas: vale o dono do arquivo aberto, e não o número no nome (`docs/o-dia-dela.md`).
- `systemctl reboot` pelo terminal recusa com outra conta logada: `systemctl reboot -i`.
- `sudo bootc rollback` duas vezes sem reiniciar no meio desfaz o pedido ("Reverting queued rollback state"): uma vez, e reiniciar. Pela tela quem pede é o `novasce-helper versao`, que lê a ordem antes; conta, senha, rede ou papel que passe a morar em outro arquivo do `/etc` entra na lista dele (`docs/voltar-versao.md`). Só a versão com as contas em dia (`/var/lib/novasce-versao/contas.json`) leva as dela para a outra: nada novo copia `/etc` sem olhar essa marca.
- Script servido por `curl | bash` chega pela entrada padrão: comando que lê a entrada dentro dele leva `</dev/null`, senão come o resto do script. Script que pergunta (o `gravar-pendrive.sh`) roda com `bash <(curl ...)`.
- Unidade do systemd com `InaccessiblePaths` no `/etc/shadow` ou no `/etc/gshadow` não liga: o SELinux nega, e o registro só diz "skipped". Caixa nova se prova no `tests/volta-vm.sh`, que tem SELinux; no CI e no contêiner ela passa.

### Instalador e testes
- O `anaconda-iso` do bootc-image-builder, sem kickstart próprio, apaga todos os discos (`clearpart --all` e `autopart`, sem cifra). O kickstart da casa vai sempre e não tem linha de disco; `tests/instalador.test.sh` recusa `clearpart`, `autopart`, `part`, `zerombr` e `ignoredisk`.
- O builder vai preso pelo digest, e não por etiqueta: o de novembro de 2026 em diante não conhece `aurora-45`, e o de antes procura os repositórios no `/etc/yum.repos.d`, que o Fedora 45 esvaziou. O contorno, e quando ele sai, está no alto do `instalador/gerar.sh`. `--force-repo` não serve: desliga a conferência de assinatura dos pacotes.
- O builder faz o `bootc switch` sem conferir assinatura; o `%post` da casa vem depois e troca para `--enforce-container-sigpolicy`.
- Pacote novo no GHCR nasce privado: sem "Public", a máquina não baixa (roteiro, item 0.3).
- Token falso de teste se gera na hora: repetido tem entropia baixa e o gitleaks não dispara; escrito no repositório, a proteção de push do GitHub o toma por real (`tests/imagem-m3.sh`).

## Convenções

- Peça nova na imagem: compila no estágio `apps` (`Containerfile` ou `build_files/apps-m3.sh`), instala em `/out`, liga a unidade em `build_files/32-m3-servicos.sh` ou `60-servicos.sh` e ganha uma linha em `tests/imagem.sh` ou `tests/imagem-m3.sh`.
- Script de montagem novo: `build_files/NN-assunto.sh`, com `set -euo pipefail`, falhando de propósito quando falta algo. O `rodar.sh` só roda `[0-9][0-9]-*.sh`, em ordem.
- A imagem não carrega estado de máquina: papel, registro e contas nascem em `/etc` e `/var` pelo Preparar e pelo `novasce-helper` (fontes em `/usr/share/novasce/sede/` e `/usr/share/novasce/autonoma/`); pasta de estado nasce por `tmpfiles.d`, nunca em `system_files/var/`.
- Config: padrão em `/usr/share/novasce/config.toml` e `apps.toml`; a máquina reforça em `/etc/novasce/` só a chave que muda. O `config.toml` recusa chave desconhecida: chave nova entra no `Config` de `novasce-core/src/config.rs` no mesmo PR.
- Ação de root é subcomando do `novasce-helper`, chamado por `pkexec` (política `com.novasce.helper`: só `wheel`, local e ativo). O serviço root por socket (`novasce-sinal-local`) sabe quem pediu pelo `SO_PEERCRED`, nunca por campo da mensagem.
- Segredo nunca na linha de comando (qualquer conta lê `/proc/<pid>/cmdline`): entrada padrão ou arquivo 0600 (`novasce-casa/src/arquivo_privado.rs`). Tipo que carrega token tem `Debug` escrito à mão, para o token não ir para log.
- O Tenancy só conhece os papéis `sede` e `notebook`: a `autonoma` se registra como `sede` (`Papel::no_tenancy`).
- Contrato com o Tenancy em camelCase. A máquina pode passar semanas numa versão: campo novo que o OS lê entra com `#[serde(default)]`, e as rotas `/os/*` não mudam de forma.
- Apps Tauri: comando novo em `src-tauri/src/`, registrado no `generate_handler!`; no Começar, na Ajuda, nos Ajustes e na Nuvem, o par em `src/ponte.ts` e `src/ponte-falsa.ts`. `VITE_PONTE=falsa npm exec -w apps/comecar -- vite` abre a tela no navegador, sem Tauri, `?tela=` escolhe o passo e `?falha=` (`rede`, `vencido`, `instalacao`, `github`, `espacos`) mostra cada falha.
- Interface: hover, foco, pressionado e seleção só mudam cor, fundo, contorno e sombra (`propriedadesProibidasEmEstados`, de `@novasce/ui/teste`). Cores, letras e movimento saem de `ui/src/tokens.ts` e `tokens.css`; cor ou letra escrita no `estilo.css` de um app derruba `ui/src/estilos.test.ts`, e par de cor novo entra no teste de contraste (`tokens.test.ts`).
- Marca nas telas: fundo branco, sem versão escura, um peso de letra só. Título é o `Titulo` (uma palavra em itálico) e a onda é a `Frequencia`: uma por janela, sem texto por cima, que acorda com a tela e descansa; nunca ligada ao que a pessoa digita.
- Texto de tela em português e sem travessão. Nada novo nasce com o ponto do meio como separador; a tela que for mexida sai sem ele, e o teste que confere o texto muda junto.
- Logo não se gera nem se redesenha: o cata-vento sai de `marca/catavento.svg` e os ícones dos apps de `marca/apps/compor.py` (README da pasta).
- Nada reinicia sozinho: o `uupd` só prepara e o aviso de atualização pede; reinício só pelo botão da pessoa.

## O que não fazer

- Pôr segredo na imagem ou no repositório. Valor que não pode ser público não entra nem por variável de build; `cosign.key` fica fora (está no `.gitignore`).
- Montar a imagem ou compilar os apps Tauri num Mac: a imagem é x86_64 e sairia em horas, por emulação.
- Mudar o `ID=aurora`, trocar a política de assinatura inteira ou pôr linha de disco no kickstart.
- Mesclar, rodar o `build` à mão, ligar ou desligar workflow ou trocar a chave de assinatura sem o OK de quem administra o repositório.
