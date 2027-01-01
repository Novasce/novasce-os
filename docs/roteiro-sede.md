# Roteiro do teste na sede · Novasce OS M1

## TLDR

- O que se prova: a sede gera o instalador da casa, a máquina instala por ele já na imagem assinada da Novasce, mostra a marca no boot e no login, passa pelo Preparar esta máquina, entra sozinha na conta Sede com a Sala e atualiza e volta de versão.
- Quem faz: quem administra a sede, sentado na máquina (RTX 2060).
- Quanto tempo: umas 2 horas, com a instalação.
- Marcado com **[só na máquina]**: o que o CI não consegue provar e só se confirma olhando a tela.
- Sem a imagem publicada não há instalador da casa: só o item 0.6, o passo 0 (se a máquina já tem sistema), o 1 e o plano B até o B3b, que confere a Sala no navegador.
- **Disco cifrado é obrigatório.** Em 26/10 a sede foi instalada sem a cifra, e cifrar depois quer dizer reinstalar. Sem o disco cifrado, parar no passo 2.
- Guiado pelo Mac: ver [Pela ponte](#pela-ponte-guiado-pelo-mac) antes de mandar o primeiro script.
- **Instalador da casa (desde 29/10):** a sede gera o pendrive que já instala o Novasce OS ([G](#g-gerar-o-instalador-na-sede)). Os passos 2 a 4 usam esse pendrive, sem terminal. O caminho antigo (Aurora e `bootc switch`) ficou como [plano B](#plano-b-pendrive-do-aurora-e-a-troca-pelo-terminal).

## Pela ponte (guiado pelo Mac)

Em 26/10 a sessão foi guiada com a ponte do brain (`_meta/scripts/ponte-sede/`): o Mac serve scripts curtos na rede local e a máquina roda `curl -sS <ip-do-mac>:8765/<nome> | bash`. Num `curl | bash`, o script chega pela entrada padrão.

- Todo comando que lê a entrada padrão leva `</dev/null` dentro do script. Sem isso ele come o resto do script, e os comandos seguintes nunca rodam. Em 26/10 o `ausearch` fez o script do passo 13 sumir cinco vezes. Os scripts da ponte também põem `</dev/null` no `kwriteconfig6`, no `pkill` e no `curl` que devolve a saída.
- Comando que pede senha ou resposta não vai pela ponte: `sudo novasce-primeiro-uso` (passo 11), `ujust toggle-tpm2` (passo 12), o `pkexec` do 8b, `passwd` e o `watch` do passo 7. Esses se digitam na máquina.
- O gravador do pendrive pergunta o aparelho e a frase de confirmação: roda no Konsole com `bash <(curl -sS <ip-do-mac>:8765/pendrive)`, nunca num `curl | bash`.
- Reiniciar com a Sede aberta: `systemctl reboot -i`. Sem o `-i`, o `systemctl reboot` recusa, porque a sessão da Sede é de outra conta (27/10).
- O `sudo` pede a senha no próprio terminal da máquina (ele lê o `/dev/tty`, não a entrada padrão). Nenhum script lê, guarda ou envia senha.
- Na conta Sede não há terminal (passo 8). Os scripts rodam na conta de administrador.

## Antes de sair de casa

| # | Conferir | Como | Resultado esperado |
|---|---|---|---|
| 0.1 | Repositório público e chave criada (M0, itens 1 e 2) | `gh repo view Novasce/novasce-os --json visibility` | `PUBLIC`, e `cosign.pub` no `main` |
| 0.2 | As duas imagens publicadas e assinadas | `cosign verify --key cosign.pub ghcr.io/novasce/novasce-os:stable-nvidia` | `Verification for ghcr.io/novasce/novasce-os:stable-nvidia` sem erro |
| 0.3 | O pacote do GHCR está público | github.com/orgs/Novasce/packages/container/novasce-os/settings, "Change visibility" | `Public`. Sem isso, a máquina não baixa a imagem |
| 0.4 | A versão publicada | `skopeo inspect docker://ghcr.io/novasce/novasce-os:stable-nvidia \| jq -r '.Labels["org.opencontainers.image.version"]'` | `AAAA.MM.DD.N` |
| 0.5 | O Kingston de 62 GB na mochila. Na sede ele vira o instalador da casa ([G](#g-gerar-o-instalador-na-sede)), e o Aurora sai dele | o ISO do Aurora continua no Mac, em `~/Downloads/aurora-iso/`, para o [plano B](#plano-b-pendrive-do-aurora-e-a-troca-pelo-terminal) | `shasum -a 256 -c aurora-nvidia-open-stable-x86_64.iso-CHECKSUM` responde `OK` nessa pasta |
| 0.6 | Senha forte para o disco, com **6 caracteres ou mais** (o instalador recusa menos), e senha de administrador do BIOS (passo 1) | no gerenciador de senhas, nunca no brain | as duas anotadas |

## G. Gerar o instalador na sede

Na sede, na conta de administrador, com a versão nova já publicada (item 0.4). A sede baixa as duas imagens assinadas do GHCR e monta um ISO de cada uma com o bootc-image-builder (tipo `anaconda-iso`). Precisa de 45 GB livres e leva uns 40 a 80 minutos para os dois. Nada reinicia.

```bash
curl -fsSLO https://raw.githubusercontent.com/Novasce/novasce-os/main/instalador/gerar.sh
sudo bash gerar.sh            # os dois; só um: sudo bash gerar.sh padrao
ls -lh /var/lib/novasce-instalador/
```

Pela ponte: `curl -sS <ip-do-mac>:8765/inst | bash` faz o mesmo e manda o andamento ao Mac a cada 5 minutos.

**Esperado:** `novasce-os-AAAA.MM.DD.N-nvidia.iso` e `-padrao.iso`, cada um com o `.sha256` e um `.txt` com a versão, o digest e o builder. A versão é a do item 0.4. Se o `podman pull` da imagem da casa recusar a assinatura, parar: o ISO só sai de imagem assinada com a chave da casa.

**Gravar o pendrive.** Gravar apaga tudo o que está no Kingston, inclusive o Aurora.

```bash
curl -fsSLO https://raw.githubusercontent.com/Novasce/novasce-os/main/instalador/gravar-pendrive.sh
sudo bash gravar-pendrive.sh
```

1. Escolher o ISO pelo número: NVIDIA para a sede e máquinas com placa NVIDIA; padrão para os notebooks.
2. Na tabela do `lsblk`, achar o Kingston: `TRAN` usb, `RM` 1, uns 57,7G (62 GB contados em GiB).
3. Digitar o nome da coluna NAME (por exemplo `sdb`) e depois `APAGAR sdb`.

**Esperado:** "Gravação conferida: o pendrive bate com o ISO". O script recusa o disco do sistema, o que não está no USB, partição no lugar do aparelho e frase diferente, e não grava nada nesses casos.

## 0. Antes de apagar o sistema que já está lá

Só se a máquina já tem um sistema. Em 10/2026 a sede ainda tem o Fedora antigo, e o passo 2 apaga o disco inteiro.

1. Entrar na máquina e abrir um terminal.
2. `ls /home` e `du -sh /home/* 2>/dev/null`: o que importar sai antes, para o Drive ou para o Mac (`scp`). O pendrive não serve: ele é o instalador.
3. `ls ~/.ssh`: se a chave desta máquina foi cadastrada no GitHub (Settings, SSH keys), apagar de lá depois da instalação. A chave morre com o disco.
4. A sede não tem cabo de rede: a internet vem de um adaptador Wi-Fi USB. Anotar o modelo (`lsusb`) e o driver: `nmcli device` dá o nome do Wi-Fi e `modinfo -F filename $(ethtool -i <nome> | awk '/^driver/{print $2}')` mostra de onde ele vem.

**Esperado:** nada a salvar, ou tudo copiado para fora. O driver do Wi-Fi mora em `.../kernel/drivers/...`, que vem no Aurora. Se morar em `extra` ou `updates`, foi instalado à parte e o Aurora não terá: levar o cabo USB do celular e usar a internet dele pelo USB (ancoragem) no 3b.

## 1. BIOS

1. Ligar e entrar no setup do BIOS (Del ou F2).
2. Ligar o TPM (Intel PTT ou AMD fTPM).
3. Ligar o Secure Boot no modo padrão.
4. Pôr senha de administrador no BIOS.
5. Ordem de boot: o pendrive primeiro.

**Esperado:** a tela de segurança mostra TPM 2.0 ligado e Secure Boot "Enabled".

## 2. Instalar pelo pendrive da Novasce

1. Dar boot pelo pendrive (ordem do BIOS do passo 1, ou o menu de boot do F8/F12) e escolher a primeira linha do menu, a de instalar.
2. Se o instalador pedir idioma, Português (Brasil).
3. **Destino da instalação:** marcar só o disco principal. Se a máquina tiver um segundo disco (o do Windows, em 10/2026 um SSD à parte para jogos), deixar desmarcado. Configuração automática.
4. Marcar **Criptografar meus dados**, **Concluído** e digitar a senha do item 0.6 duas vezes. **Obrigatório:** sem a cifra, não seguir. Cifrar depois quer dizer reinstalar, o passo 11 (agentes) só roda com o disco cifrado e o 12 (TPM) não existe sem ele.
5. Se o disco já tem sistema, o instalador avisa que falta espaço: **Recuperar espaço**, **Excluir tudo**, **Recuperar espaço**. É a única tela que apaga o disco, e só com esses cliques.
6. **Iniciar a instalação.** Não há tela de usuário nem de senha de root: a conta nasce no primeiro boot (passo 3).

**Esperado:** a instalação termina e mostra **Reiniciar o sistema**. Nenhum disco foi apagado antes do clique do item 5.

**[só na máquina]:** anotar o texto da linha do menu de boot, quais telas o instalador mostrou no resumo e se alguma pediu algo além do disco e da cifra.

Por que nada apaga sozinho: sem um kickstart próprio, o `anaconda-iso` do bootc-image-builder monta um kickstart automático com `clearpart --all` e `autopart`, que apaga todos os discos sem perguntar e sem cifra (conferido no código do `osbuild/images`, 29/10). O instalador da casa sempre leva o kickstart dele, que não tem nenhuma linha de disco: a escolha e a cifra ficam na tela. O teste `tests/instalador.test.sh` recusa o kickstart que tiver `clearpart`, `autopart`, `part`, `zerombr` ou `ignoredisk`.

## 3. Primeiro boot: MOK, senha do disco e a conta

1. Tirar o pendrive e reiniciar.
2. Na tela azul do MOK: **Enroll MOK**, **Continue**, senha `universalblue`, **Reboot**. É igual ao Aurora: o instalador da casa importa a mesma chave da Universal Blue, do mesmo jeito. Numa máquina que já tinha a chave (a sede, desde 26/10), a tela azul pode não aparecer.
3. Digitar a senha do disco, já na tela teal da Novasce.
4. O **Plasma Setup** abre antes do login, como no Aurora: idioma, teclado, fuso, rede (o Wi-Fi entra aqui, se não houver cabo) e uma conta de **administrador**.
5. Entrar na conta de administrador. Num terminal: `mokutil --sb-state` e `nvidia-smi` (só no NVIDIA).

**Esperado:** `SecureBoot enabled`; `nvidia-smi` mostra a GeForce RTX 2060. A conta nova já nasce na imagem da Novasce, com o dock e o papel de parede da casa (o defeito 5 de 27/10 não acontece).

Se não houve tela azul e o `nvidia-smi` não acha a placa: `sudo mokutil --import /etc/pki/akmods/certs/akmods-ublue.der` (senha `universalblue` duas vezes), `systemctl reboot` e fazer o **Enroll MOK**.

## 4. Conferir a origem e a assinatura

Não há troca de imagem: a máquina já nasceu no Novasce OS.

```bash
rpm-ostree status | head -n 5
sudo bootc upgrade --check
grep IMAGE_VERSION /usr/lib/os-release
```

**Esperado:** `ostree-image-signed:docker://ghcr.io/novasce/novasce-os:stable-nvidia` (ou `stable-padrao`), já no primeiro boot; o `upgrade --check` sem erro de assinatura; `IMAGE_VERSION` igual à do `.txt` ao lado do ISO.

Como a assinatura vale já na primeira atualização: o ISO leva uma cópia da imagem, e o próprio builder deixa a origem como `ostree-unverified-registry`. O `%post` da casa roda depois dele e troca para `bootc switch --mutate-in-place --enforce-container-sigpolicy --transport registry ghcr.io/novasce/novasce-os:stable-<variante>`, o mesmo que o ISO do Aurora faz com a imagem deles. A política da imagem exige a chave da casa (`/usr/lib/pki/containers/novasce-os.pub`) para esse endereço.

## Plano B: pendrive do Aurora e a troca pelo terminal

Se o ISO não gerar, não der boot ou travar na instalação. É o caminho de 26 e 27/10, que pede o terminal no B4.

**Regravar o Aurora no Kingston, pelo Mac:**

```bash
cd ~/Downloads/aurora-iso
shasum -a 256 -c aurora-nvidia-open-stable-x86_64.iso-CHECKSUM
diskutil list external physical
diskutil unmountDisk /dev/diskN
sudo dd if=aurora-nvidia-open-stable-x86_64.iso of=/dev/rdiskN bs=4m status=progress
diskutil eject /dev/diskN
```

O `diskN` é o Kingston: conferir o tamanho (uns 62 GB) e o nome na saída do `diskutil list` antes do `dd`. O `dd` apaga o que estiver no aparelho. Na sede, o Fedora Media Writer faz o mesmo pela tela.

Depois, B2 a B4 e seguir do passo 5.

### B2. Instalar o Aurora NVIDIA

1. Dar boot pelo pendrive e escolher instalar.
2. Usar o disco inteiro e apagar tudo. Se a máquina tiver um segundo disco (o do Windows, em 10/2026 um SSD à parte para jogos), escolher só o principal e deixar o outro desmarcado.
3. Marcar **Criptografar meus dados** e usar a senha do item 0.6. **Obrigatório:** sem a cifra, não seguir. Cifrar depois quer dizer reinstalar a máquina, o passo 11 (agentes) só roda com o disco cifrado e o 12 (TPM) não existe sem ele.
4. Criar um usuário **administrador**.

**Esperado:** a instalação termina e pede para reiniciar. No B3, o boot pede a senha do disco: é a prova de que a cifra entrou.

### B3. Primeiro boot e a chave da Universal Blue (MOK)

1. Tirar o pendrive e reiniciar.
2. Na tela azul do MOK: **Enroll MOK**, **Continue**, senha `universalblue`, **Reboot**.
3. Digitar a senha do disco e entrar na conta de administrador.
4. Num terminal: `mokutil --sb-state` e `nvidia-smi`.

**Esperado:** boot com a marca do Aurora; `SecureBoot enabled`; `nvidia-smi` mostra a GeForce RTX 2060.

### B3b. Sem a imagem: a Sala no navegador

Só enquanto a imagem da Novasce não está publicada. Com a imagem, pular para o B4: a Sala abre sozinha no passo 8. Precisa do M2 no ar (desde 25/10) e do celular com o Tenancy.

Antes, ligar o Wi-Fi pelo ícone de rede da bandeja. Se o adaptador não aparecer, usar a internet do celular pelo cabo USB (ancoragem).

1. Na conta de administrador, abrir o Firefox, que vem no Aurora (se não houver, instalar pela Discover), em `tenancy.novasce.com/sala`. F11 deixa em tela cheia.
2. No celular, abrir **Máquinas e telas** no Tenancy. Em **Pedidos novos**, conferir que o código é o da TV, clicar **Aprovar** e manter o nome "Tela da sede".
3. Esperar a TV trocar sozinha. Ela pergunta a cada 3 segundos.
4. Na TV, clicar **Ver tudo**, ler o QR com o celular, entrar e tocar em **Mostrar na TV**.
5. Fechar o Firefox e abrir de novo em `tenancy.novasce.com/sala`.
6. Em **Máquinas e telas**, seção **Telas**, clicar **Revogar** na "Tela da sede" e confirmar.

**Esperado:**

- Passo 1: "Conectar esta tela à Sala", um código de 6 letras e "Esperando aprovação · o código vale 10 minutos". Código vencido troca sozinho por um novo.
- Passo 2: o aviso "Tela aprovada. A Sala aparece nela em instantes."
- Passo 3: a Sala no modo discreto, sem dinheiro nem cliente, com os blocos Agentes, Quadro de hoje, Saúde dos sistemas, Números e Mural. Agentes vazio é o esperado: o executor só sobe na sede com a imagem (passo 11). Na Saúde, SOPEC ou Tenancy sem alvo quer dizer que o Endereço de produção do produto está vazio (Produtos, aba Técnico).
- Passo 4: "Ver tudo · esperando o login no celular" e, depois do toque, "Ver tudo · volta ao discreto em" com a contagem dos 10 minutos e o botão **Voltar ao discreto**.
- Passo 5: a Sala abre já pareada, sem pedir código. O token fica no navegador.
- Passo 6: "Tela revogada. Ela volta a mostrar o código para conectar." Na leitura seguinte, a TV mostra "O acesso desta tela foi revogado. Peça a aprovação de novo com o código abaixo."

Se a TV ficar na Sala até a imagem chegar, pular o passo 6 e, nas Configurações do Sistema da conta de administrador, desligar o apagar da tela, a suspensão e o bloqueio automático. Quando a imagem chegar, revogar esta tela: a conta Sede pareia a dela no passo 8.

### B4. Trocar para a imagem da Novasce

```bash
sudo bootc switch --enforce-container-sigpolicy ghcr.io/novasce/novasce-os:stable-nvidia
sudo bootc status
```

**Esperado:** o download termina com `Queued for next boot`; `bootc status` mostra `ghcr.io/novasce/novasce-os:stable-nvidia` em **staged**.

O nome da máquina não se troca aqui. O assistente do primeiro boot (Plasma Setup) grava um nome (em 26/10, o da conta de administrador), e o Preparar grava `novasce-sede` no passo 7.1, antes do registro.

Por que passa já na primeira vez: o `--enforce-container-sigpolicy` exige que a política da máquina recuse por padrão o que não tem regra, e a do Aurora recusa. Esta primeira troca confia no TLS do GHCR, porque o Aurora ainda não conhece a chave da Novasce. A partir do próximo boot, a política da própria imagem confere a chave da casa em toda atualização (passo 6).

## 5. Reiniciar e ver a marca

Com o instalador da casa, a marca já aparece desde o passo 3: conferir a lista abaixo reiniciando uma vez. No plano B, este é o primeiro boot depois do B4.

```bash
systemctl reboot
```

**Esperado [só na máquina]:**

- Boot: fundo teal, cata-vento branco **parado** no centro e uma linha fina que enche. Nenhum ícone girando, nenhum pontinho.
- Pedido da senha do disco (o TPM ainda não está ligado): o mesmo fundo teal, o texto "Digite a senha do disco" e um ponto por letra.
- Tela de login: o papel de parede teal com o cata-vento gigante tom sobre tom.
- Depois do login, a abertura: teal, cata-vento parado e a linha que anda até o fim.
- Área de trabalho B: barra fina no alto (cata-vento no menu, menu do app, bandeja e relógio) e dock flutuante embaixo com os apps.
- Papel de parede: o teal da Novasce na área de trabalho, não o do Aurora nem o padrão do KDE. No plano B, a conta de administrador nasceu no Aurora, antes da troca: ela também tem que mostrar o da Novasce. Se não mostrar, anotar e conferir `grep novasce-papel ~/.config/plasmashellrc` (o Plasma anota ali os scripts de atualização que já rodou).
- Ícones do dock: o Tenancy com o cata-vento branco no degradê teal; Claude, ChatGPT, Gemini e WhatsApp com a marca de cada um num quadrado branco; o Material da casa com a pasta de documentos do KDE. Nenhum quadrado colorido com uma letra.

## 6. Conferir a assinatura

```bash
rpm-ostree status | head -n 5
jq '.transports.docker["ghcr.io/novasce/novasce-os"]' /etc/containers/policy.json
sudo bootc upgrade --check
grep IMAGE_VERSION /usr/lib/os-release
```

**Esperado:** `ostree-image-signed:docker://ghcr.io/novasce/novasce-os:stable-nvidia`; a regra `sigstoreSigned` com `/usr/lib/pki/containers/novasce-os.pub`; o `upgrade --check` sem erro de assinatura; `IMAGE_VERSION` igual ao item 0.4.

## 7. Preparar esta máquina

O Preparar abre sozinho no login da conta de administrador. Se não abrir, procurar "Preparar esta máquina" no menu.

São quatro perguntas. Fechar, desligar ou faltar luz em qualquer uma volta para a mesma.

| Passo | O que fazer | Esperado |
|---|---|---|
| 7.1 Para que ela serve | Escolher **Fica na TV** e Continuar | A linha diz "Placa de vídeo encontrada: NVIDIA GeForce RTX 2060. Esta máquina usa a versão com NVIDIA." O KDE pede a senha de administrador uma vez. O nome da máquina passa a ser `novasce-sede` (é o nome que o registro manda ao Tenancy). Se o Chrome da conta de administrador estava aberto e reclamar que o perfil está "em uso em outro computador", desbloquear o perfil pelo botão do próprio aviso: é o nome que mudou |
| 7.2 Rede, com cabo | Nada | A pergunta passa sozinha, e a lateral diz "Rede: cabo" |
| 7.2b Rede por Wi-Fi (sem cabo; na sede é o caminho, porque lá não há cabo) | Tirar o cabo antes de abrir, escolher a rede, digitar a senha e clicar **Conectar** | Segue sozinho para o código. Com a senha errada, "A senha de" e o nome da rede "não serviu", e a rede não fica em `nmcli connection show` |
| 7.3 Código | Aprovar o código de 6 letras em **Máquinas** no Tenancy | "Esperando a aprovação. Continua sozinho.", depois "Aprovada.", e a próxima pergunta vem sozinha. `sudo ls -l /var/lib/novasce/maquina.json` mostra `-rw-------` e dono `root` |
| 7.3b Código recusado (teste opcional) | Recusar no Tenancy | "Quem administra recusou este código." e o botão **Pedir outro código** |
| 7.3c Código vencido (teste opcional) | Esperar 10 minutos sem aprovar | O código troca sozinho, sem pedir a senha de administrador, e a linha diz que o de antes venceu. Depois de seis seguidos (uma hora), para e deixa pedir outro |
| 7.3d Desligar no meio (teste opcional) | Com o código na tela, desligar no botão e ligar | Volta ao código, com um novo |
| 7.3e Papel errado (teste opcional) | Com o código na tela, **Voltar ao começo**, escolher outro papel e seguir | Um código novo. O de antes não vale mais nesta máquina: se alguém o aprovar no Tenancy, ele fica lá como uma máquina que nunca dá sinal, e quem administra o apaga |
| 7.4 Contas pessoais | Criar uma conta de teste ("Teste Sede", `teste@novasce.com`), digitar uma senha de teste duas vezes (8 caracteres ou mais) e clicar **Concluir** | Com as duas senhas diferentes, "As duas senhas não batem." e o **Criar a conta** apagado. Com as duas iguais: "Contas nesta máquina: teste." e a tela "Tudo pronto" |

Conferência do Wi-Fi (só se o 7.2b foi feito). A senha vai só na conversa com o NetworkManager, nunca pela linha de comando. Depois de conectar:

```bash
nmcli -g connection.permissions connection show "<nome da rede>"
nmcli -s connection show "<nome da rede>" | grep psk
```

**Esperado:** a primeira linha sai vazia (a rede é da máquina); `802-11-wireless-security.psk` com a senha digitada (o `-s` mostra o segredo de propósito: não copiar essa saída para lugar nenhum) e `psk-flags: 0`. É o que reconecta a máquina: no passo 8, depois de **Reiniciar agora**, sem cabo, ela volta sozinha ao Wi-Fi (`nmcli -t -f ACTIVE,SSID device wifi | grep '^yes'` mostra a rede) **[só na máquina]**.

Wi-Fi conectado depois, pelo ícone de rede, numa conta sem administração **[só na máquina]**: conectar, esperar um minuto e conferir.

```bash
nmcli -g connection.permissions connection show "<nome da rede>"
journalctl --user -u novasce-barra -b | grep rede
```

**Esperado:** a primeira linha sai vazia (a rede é da máquina) e o registro diz "agora é da máquina". Depois, reiniciar sem cabo e **não** entrar em conta nenhuma: a máquina aparece no Tailscale. Rede de empresa (com usuário e senha), com IP fixo ou outro ajuste à mão fica só na conta, e o registro diz por quê.

Conferir no terminal:

```bash
cat /etc/novasce/papel
hostnamectl hostname
getent passwd sede teste
id teste
cat /etc/plasmalogin.conf.d/50-novasce-sede.conf
systemctl status novasce-sinal.timer --no-pager
sudo ls -l ~sede/.config/kwalletrc ~sede/.config/ksmserverrc \
  ~sede/.var/app/com.google.Chrome/config/chrome-flags.conf \
  ~sede/.local/share/applications/org.kde.konsole.desktop \
  ~sede/.local/share/applications/novasce-voltar-a-sede.desktop
grep Exec /usr/local/share/applications/novasce-voltar-a-sede.desktop
sudo chage -l teste | head -n 1
```

**Esperado:** `sede`; `novasce-sede`; as duas contas, a `sede` terminando em `/usr/sbin/nologin` (é o que a tira da lista da tela de login); `teste` **sem** `wheel`; `[Autologin]` com `User=sede` e **sem** `Relogin`; o timer do sinal ativo; os cinco arquivos da Sede com dono `sede`; `Exec=/usr/bin/novasce-voltar-a-sede`; a última troca de senha da `teste` com a data de hoje, nunca "password must be changed".

A senha da conta pessoal vai do Preparar ao ajudante pela entrada padrão, nunca pela linha de comando. Para conferir, deixar `watch -n 0.2 'pgrep -af novasce-helper'` aberto em outro terminal durante o **Criar a conta**: nenhuma linha traz a senha.

Quantas vezes a senha de administrador foi pedida no Preparar **[só na máquina]**: o esperado é uma vez a cada 5 minutos. Anotar se pediu mais.

## 8. A sede entra sozinha na Sala

Clicar **Reiniciar agora**.

**Esperado [só na máquina]:**

- Depois do boot, nenhuma tela de login: a conta Sede entra sozinha.
- O Chrome abre em tela cheia. Sem o M2: a página "A Sala chega com o Tenancy". Com o M2: a Sala, que pede o pareamento da tela na própria página.
- Com o M2: parear a TV na página da Sala e reiniciar. Depois do boot, a Sala abre já pareada, sem pedir código de novo (o token fica no perfil do Chrome da Sede; o sistema não guarda token de tela).
- No primeiro boot, o Chrome pode levar alguns minutos para aparecer (está sendo instalado). Enquanto isso, fica o papel de parede teal.
- A tela não apaga sozinha e a máquina não suspende.
- Nenhuma janela da carteira do KDE por cima da Sala, nem no primeiro boot nem depois de reiniciar.
- Sem terminal na Sede: no menu, buscar "Konsole" não acha nada, e o Ctrl+Alt+T não abre janela.
- Sem "Voltar à Sede" na Sede: no menu, buscar "Voltar" não acha nada.

Página de reserva, sem o Tenancy: tirar o adaptador Wi-Fi USB e reiniciar.

**Esperado [só na máquina]:** o Chrome abre a página "A Sala chega com o Tenancy", com o cata-vento no alto. Nunca "Não foi possível acessar seu arquivo" (era o defeito de 26/10). Repor o adaptador: em até 1 minuto, a Sala abre sozinha no lugar da reserva.

## 8b. Sede preparada antes desta versão

Só numa sede que passou pelo Preparar antes da versão com o "Voltar à Sede" (a de 27/10 foi preparada na 2026.10.27.1). Uma sede nova já sai assim do passo 7. Na conta de administrador, no terminal da máquina (o KDE pede a senha de administrador):

```bash
pkexec /usr/libexec/novasce/novasce-helper preparar-sede
getent passwd sede
ls /usr/local/share/applications/
systemctl reboot -i
```

**Esperado:** a linha `{"evento":"sede"}`; a `sede` terminando em `/usr/sbin/nologin`; `novasce-voltar-a-sede.desktop` na pasta; depois do boot, a Sede entra sozinha com a Sala, como no passo 8. Se a Sede **não** entrar sozinha (a tela de login fica parada), voltar o shell na conta de administrador com `sudo usermod -s /bin/bash sede` e reiniciar: a entrada automática não aceitou o nologin, e isso vai para o cartão.

As contas pessoais criadas antes desta versão continuam com a senha que têm.

## 9. Conta pessoal sem sudo

1. No menu da Sede, **Trocar usuário**: aparece a tela de login com as contas pessoais, e não a Sede de novo (em 26/10, com o `Relogin=true`, a tela ficava preta). A **Sede não aparece na lista** (shell nologin). Entrar como `teste`, com a senha digitada no passo 7.4.
2. Abrir o Konsole e rodar `sudo -v`.
3. Ainda no Konsole: `xdg-settings get default-web-browser` e `xdg-mime query default x-scheme-handler/https`.
4. Clicar num link qualquer (por exemplo, no "Sobre este sistema").

**Esperado [só na máquina]:** a `teste` entra de primeira com a senha do Preparar, sem pedir senha nova (em 27/10, a senha vazia vencida não entrava); o `sudo -v` responde que `teste` não está no sudoers; o avatar do login mostra a inicial "T" no círculo teal claro; os dois comandos respondem `com.google.Chrome.desktop` e o link abre no Chrome, não no Firefox.

## 10. Voltar à Sede

Escolher a Sede no Trocar usuário abria uma segunda sessão dela, que travava (27/10): a tela de login só reaproveita sessão aberta por ela mesma, e a da Sede é aberta pela entrada automática. Agora a Sede nem aparece na lista, e a volta é pelo menu da conta pessoal.

1. Na `teste`, abrir o menu e buscar **Voltar à Sede**. Clicar.
2. Na conta de administrador: `loginctl list-sessions`.
3. Voltar à `teste` pelo Trocar usuário (senha da `teste`), abrir o Konsole e rodar `/usr/bin/novasce-voltar-a-sede` duas vezes seguidas, com uns segundos entre elas.
4. Conta pessoal que encerra a sessão com a Sede aberta por trás: entrar na `teste` pelo Trocar usuário, menu, **Encerrar sessão**, e não entrar em nada por 3 minutos.
5. Na conta de administrador: `journalctl -u novasce-sede-guarda -b --no-pager | tail -n 5`.

**Esperado [só na máquina]:**

- 1: a `teste` tranca e a TV volta para a Sede já aberta, com a Sala como estava. Nenhuma tela travada, nenhum Chrome reabrindo.
- 2: uma sessão só da `sede` no `seat0`. Duas quer dizer que a volta abriu outra Sede: anotar.
- 3: a primeira volta para a Sede; a segunda nem roda (a `teste` está trancada por trás). Ao entrar de novo na `teste`, os apps continuam abertos.
- 4: a tela de login fica uns 2 minutos e a Sede volta para a frente sozinha, sem reiniciar a tela de login (a Sala não recarrega).
- 5: a linha "A TV ficou 2 minutos no login com a Sede aberta por trás. A Sede volta para a frente." uma vez para o item 4.

## 10b. A Sede volta sozinha

Sem o `Relogin=true`, quem devolve a Sede é a guarda (`novasce-sede-guarda.service`).

1. Na Sede, abrir o menu (tecla Windows) e **Encerrar sessão**. Na tela de login, não entrar em nada por 2 minutos.
2. Repetir com uma conta pessoal aberta por trás (passo 9, sem encerrar a sessão dela): na Sede, **Encerrar sessão**, e esperar 3 minutos.
3. Na `teste`, com a Sede fechada (item 2), buscar **Voltar à Sede** no menu.
4. Na conta de administrador: `journalctl -u novasce-sede-guarda -b --no-pager | tail -n 5`.

**Esperado [só na máquina]:** no 1, depois de uns 2 minutos a tela de login reinicia e a Sede entra sozinha, com a Sala. No 2, nada acontece: a conta pessoal segura a guarda, e a Sede volta quando ela encerrar a sessão. No 3, o aviso "A Sede não está aberta. Encerre a sua sessão, e em uns 2 minutos a TV volta para a Sala.", e a `teste` não tranca. No 4, a linha "A TV ficou 2 minutos só no login. A tela de login reinicia para a Sede entrar." uma vez para o item 1.

## 11. Agentes

Na conta de administrador, a caixa que os agentes leem (uma linha; fica só nesta máquina, nunca na imagem):

```bash
echo 'endereco@da-caixa' | sudo tee /etc/novasce/agentes-email >/dev/null
sudo novasce-primeiro-uso
```

Seguir os passos impressos (chaves de deploy, login do Claude, setup, doctor). Só com o doctor verde:

```bash
sudo systemctl enable --now novasce-assistente.timer
systemctl status novasce-assistente.timer --no-pager
sudo flock -n /run/novasce-agentes/rodada.lock true && echo "fora de uma rodada"
```

**Esperado:** timer ativo; `runner.log` crescendo em `/var/lib/novasce-agentes/assistentes/state/`; durante uma rodada o `flock` não consegue a trava, e entre rodadas imprime "fora de uma rodada".

## 12. Disco pelo TPM

A receita do Aurora mudou de nome (27/10): é `ujust toggle-tpm2`, que roda o `/usr/bin/luks-tpm2-autounlock`. Escolher **Enable** e responder não ao PIN. A senha do disco é pedida uma vez.

```bash
ujust toggle-tpm2
sudo cryptsetup luksDump /dev/nvme0n1p3 | grep -A2 Tokens
systemctl reboot -i
```

**Esperado:** um token `systemd-tpm2` no `luksDump`; o boot não pede mais a senha do disco e chega sozinho à Sala.

## 13. Sinal

```bash
sudo systemctl start novasce-sinal.service
journalctl -u novasce-sinal -n 5 --no-pager
```

**Esperado:** com o M2 no ar e a máquina registrada, `Sinal enviado: versão AAAA.MM.DD.N, ... disco cifrado true, Secure Boot true`. Sem o M2, `O Tenancy ainda não recebe o sinal`. Sem registro, o serviço nem roda (falta o `maquina.json`).

Para registrar depois que o M2 subir: `sudo novasce-sinal pair` e aprovar o código no Tenancy.

## 14. Atualização

Quando o CI publicar uma versão nova (ou forçando a busca):

```bash
sudo systemctl start uupd.service
rpm-ostree status
sudo novasce-sinal heartbeat
```

**Esperado:** `rpm-ostree status` mostra a versão nova como **staged**; nada reinicia sozinho, nem na sede; o sinal leva a versão preparada. Reiniciar e conferir `grep IMAGE_VERSION /usr/lib/os-release`.

**[só na máquina]:** conferir com `rpm-ostree status --json | jq '.deployments[].version'` que a versão aparece no formato `AAAA.MM.DD.N`. Se vier vazia, anotar: o Sinal usa o começo do checksum no lugar.

## 15. Voltar de versão

Pela tela: [docs/voltar-versao.md](voltar-versao.md#na-máquina-de-verdade). Pelo terminal, que não leva contas nem redes criadas depois da atualização (elas ficam na versão nova, e nada vai por cima delas):

```bash
sudo bootc rollback
systemctl reboot -i
grep IMAGE_VERSION /usr/lib/os-release
```

**Esperado:** a máquina volta para a versão anterior. Para ir de novo para a mais nova: `sudo bootc rollback` e reiniciar.

## 16. Tema escuro e menos movimento

1. Configurações do Sistema, Cores, **Novasce Grafite**.
2. Configurações do Sistema, Animações, velocidade **Instantâneo**, e reiniciar a sessão.

**Esperado [só na máquina]:** fundo grafite `#1E1E20` com destaque ciano; na abertura, a linha aparece sem animar.

## 17. Máquina que trabalha sozinha, sem TV

Para uma máquina que roda os agentes e não mostra a Sala. Máquina nova: escolher **Trabalha sozinha** no passo 7.1, e os comandos de troca abaixo não são precisos. Máquina que já está em uso: na conta de administrador, no terminal ou por SSH. O primeiro comando só mostra o que muda; nada acontece sem o `--fazer`.

```bash
sudo /usr/libexec/novasce/novasce-helper trocar-papel autonoma
sudo /usr/libexec/novasce/novasce-helper trocar-papel autonoma --fazer
cat /etc/novasce/papel
sudo grep -rnE '^ *User *=.' /etc/plasmalogin.conf /etc/plasmalogin.conf.d
systemctl is-active novasce-sede-guarda.service
systemctl reboot -i
```

**Esperado:** a lista do que muda, e "Nada mudou ainda." no primeiro comando; `autonoma`; o `grep` sem nenhuma linha (o `[Autologin]` vazio que vem no `/etc/plasmalogin.conf` fica, e não faz ninguém entrar); a guarda `inactive`. Rodar o `--fazer` de novo diz "Nada a mudar."

Depois de reiniciar, **sem entrar em conta nenhuma [só na máquina]:**

- A tela de login fica parada: nenhuma conta entra sozinha e a Sala não abre. Esperar 5 minutos: a tela de login não reinicia.
- Por SSH: `systemctl list-timers 'novasce-*'` mostra o sinal e o executor (se ele já foi ligado no passo 11), e `journalctl -u novasce-sinal -b` mostra "Sinal enviado" entre 3 e 23 minutos depois de ligar (o timer sorteia até 20 minutos a mais).
- Por SSH: `journalctl -u novasce-sinal-minuto -b` diz "O Tenancy recebe o sinal de minuto em minuto." no minuto em que a rede chegou. Se a máquina ainda usa um coletor instalado à mão, o `/etc/novasce/sem-coletor` tem de existir nela antes de a versão sair, ou seja, antes do merge ([sumiu ou travou](sumiu-ou-travou.md)).
- Tirar da tomada por 15 minutos e ligar de novo: o Tenancy avisa em uns dez minutos que ela sumiu, e avisa a volta sem ninguém entrar em conta nenhuma.
- `busctl call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager CanSuspend` responde `no` ou `na`.
- Entrar numa conta pessoal e não mexer por 10 minutos: a tela não tranca. `Meta+L` continua trancando.

A conta da máquina (`docs/conta-da-maquina.md`), numa conta que administra:

1. Nos **Ajustes**, a parte **A máquina**: dar o nome e o e-mail e clicar **Guardar**.
2. Em **Conferir**, digitar a senha de administrador.
3. No terminal: `sudo runuser -u agentes -- env -C /var/lib/novasce-agentes HOME=/var/lib/novasce-agentes git config --global user.name` e `hostname`.

**Esperado [só na máquina]:** no 1, a janela da senha do KDE, e depois "Guardado. O que ela gravar no git sai como" e o nome. No 2, cada acesso com "Desta máquina", "De uma pessoa", "Não sei" ou "Sem acesso". No 3, o nome dado, e o hostname de antes. Numa máquina de outro papel, a parte não aparece.

Para a máquina voltar a trabalhar sozinha depois de faltar luz, o disco precisa abrir pelo TPM (passo 12) e a rede precisa ser da máquina (passo 7.2b). Com o disco pedindo a senha, ela para nessa tela.

Para voltar ao papel de antes: `sudo /usr/libexec/novasce/novasce-helper trocar-papel --voltar` mostra, e com `--fazer` no fim, faz. Reiniciar.

## O que só se confirma na máquina

| Item | Por que o CI não prova |
|---|---|
| O instalador da casa só apaga o disco depois do Recuperar espaço, e a cifra aparece no Destino da instalação | o Anaconda só roda com tela; o CI confere só o kickstart |
| A tela azul do MOK depois do instalador da casa e a conta nascendo no Plasma Setup | precisa do Secure Boot e do primeiro boot de verdade |
| A origem `ostree-image-signed` já no primeiro boot pelo instalador da casa | só existe numa máquina instalada |
| Entrada automática da Sede (`[Autologin]`, `Session=plasma.desktop`, sem `Relogin`) e o Trocar usuário mostrando o login | o plasmalogin só roda com tela |
| A guarda devolve a Sede depois de 2 minutos só no login, e a tela de login que reinicia entra na Sede de novo | depende do plasmalogin e do logind de verdade |
| A Sede fora da lista da tela de login (shell nologin) e a entrada automática dela continuando a valer | o plasmalogin e o PAM só rodam com tela |
| O "Voltar à Sede" no menu das contas pessoais (`/usr/local/share/applications`) e escondido na Sede | depende do menu do KDE e do `XDG_DATA_DIRS` da sessão |
| A guarda ativa a Sede que ficou por trás quando uma conta pessoal encerra a sessão | depende do logind e do plasmalogin de verdade |
| Nenhuma carteira do KDE na Sede (`--password-store=basic` e `kwalletrc`) | depende do Chrome e do KWallet na sessão |
| A página de reserva abre no Chrome do Flatpak (cópia em `~/.var/app/com.google.Chrome/sala-reserva/`) | depende do sandbox do Flatpak |
| Konsole e Executar comando fora da Sede (`shell_access=false` e o Konsole escondido) | depende do KDE aplicando a restrição |
| O papel de parede da Novasce na conta nova e na que nasceu no Aurora (`[Wallpaper]` do look-and-feel e o script de atualização do Plasma) | o Plasma só roda com tela |
| Os ícones do dock em PNG de 256 px, nítidos na TV | depende do tamanho do dock na tela |
| Layout B: alturas de 30 e 62 px, dock que se ajusta aos apps (`lengthMode = "fit"`) e raio de 8 px | o script de layout só roda no Plasma; o raio vem do tema Breeze |
| A linha da abertura chega ao fim (estágios 1 a 6 do KSplash) | precisa do KSplash de verdade |
| O pedido da senha do disco no Plymouth | precisa do boot real |
| Ícones do dock agrupando as janelas do Chrome (`StartupWMClass`) | depende do Chrome em execução |
| A janela do Preparar abre com a NVIDIA (`WEBKIT_DISABLE_DMABUF_RENDERER=1`) | precisa da placa |
| Quantas vezes a senha de administrador é pedida no Preparar | depende do agente do polkit no KDE |
| A conta nova entra com a senha digitada no Preparar | depende do plasmalogin e do PAM |
| O avatar com a inicial aparece no login | depende do accounts-daemon |
| Uma conta nova nasce clara com destaque teal | depende do Plasma aplicando o perfil |
| O Chrome é o navegador padrão de uma conta nova (`BrowserApplication` e `mimeapps.list`) | depende da ordem do `XDG_CONFIG_DIRS` na sessão |
| A Sala continua pareada depois de reiniciar (perfil persistente do Chrome) | depende da página `/sala` do M2 |
| A tela da Sede não apaga (`powerdevilrc`) | precisa da sessão |
| Na máquina que trabalha sozinha, a tela de login parada depois do boot, sem dormir e sem trancar | depende do plasmalogin, do logind e do KDE lendo `/etc/xdg/kscreenlockerrc` |
| A versão no `rpm-ostree status --json` | só existe numa máquina com deployments |

## Depois do M3 publicado

Piloto: quem administra, no computador da empresa. Cada passo diz o que fazer e o que deve aparecer.

| # | O que fazer | O que deve aparecer |
|---|---|---|
| 1 | Entrar na conta pessoal pela primeira vez | O Começar abre sozinho no passo 1, com um código |
| 2 | Entrar no Tenancy pelo botão e aprovar o código | "Feito. Oi, <nome>." e o botão vira Continuar |
| 3 | Marcar Claude e Codex e clicar em Instalar e entrar | "1 de 2: Claude.", depois "2 de 2: Codex.", com o login de cada um no navegador. Fechar no meio e reabrir: o passo 2, com as duas marcadas, e só instala a que falta |
| 4 | Clicar em Conectar o GitHub e criar, e aprovar o código no navegador | "2 de 3: criando o seu brain" sem outro clique, e `<login>-brain` privado no GitHub |
| 5 | Esperar o "3 de 3" e clicar em Continuar | Pastas `~/Brain` e `~/Espaços/Studio`, e "Pronto. É sua." |
| 6 | Ligar Documentos na nuvem, no fim | Pasta "Novasce OS/Documentos" no Drive com o que estava em Documentos |
| 7 | Fechar o Começar e entrar de novo | O Começar não abre; ele saiu do dock; volta pela Ajuda |
| 8 | Encerrar sessão e entrar na manhã seguinte | O Meu dia do Tenancy abre uma vez |
| 9 | Clicar no "?" com o Dolphin na frente | A Central com "Nesta tela · Arquivos" |
| 10 | Pedir ajuda com o retrato da tela | "Chegou na Novasce", o chamado no Tenancy com o retrato INTERNAL, o nome da máquina e a versão, e nada em `~/.local/state/novasce/chamados/fila` |
| 11 | Responder o chamado no Tenancy com tipo Solução | Aviso "A Novasce respondeu" com Resolveu e Ainda não, e o mesmo em Meus pedidos, na Ajuda |
| 12 | Desligar o Wi-Fi e pedir ajuda | "Ficou guardado", "Espera a rede" em Meus pedidos, e um chamado só ao religar, com o aviso "Chegou na Novasce" |
| 13 | Escrever uma nota no Obsidian | Em até 3 min, a nuvem verde com "salvos há N min" |
| 13b | Mudar a mesma nota em dois computadores, os dois com a nuvem em dia, e tocar no sinal **[só na máquina]** | A janela Nuvem abre em "Qual fica?"; a escolhida fica com o nome da nota e o sinal volta ao normal em até 3 min |
| 14 | Pôr um token falso numa nota | Nuvem laranja dizendo que a nota ficou só neste computador |
| 15 | Voz: Tarefa 35 inteira | Números em `docs/medicoes/voz.md` e decisão aplicada |
| 16 | Conta Sede: abrir o Navegador da Sede, logar num site e não mexer 10 min | Aviso com 30 s, Sala em tela cheia; o navegador abre de novo sem o login |
| 17 | Conta pessoal na sede: não mexer 5 min | A conta tranca e a TV volta à Sala; ao entrar de novo, os apps continuam abertos |
| 18 | Montar uma versão de teste e deixar pronta | Aviso uma vez; "Depois" deixa o sinal "x pronta"; na Sede, o canto com Reiniciar só fora de rodada |
| 19 | Tela de login | Cartão com o QR no canto; o celular abre `/os/esqueci?m=…` |
| 20 | KDE: velocidade de animação em "Instantânea" e abrir o Começar | A frequência do alto parada e o ponto do estado sem pulsar |

Premissas para conferir aqui (do plano do M3): fundo por máquina em `/etc/plasmalogin.conf` (o `conf.d` perde para o padrão do pacote), KWallet abrindo sozinho, painel da voz como camada sem roubar foco, Chrome Flatpak e título "Sala da Novasce", acesso do OAuth App aos repositórios dos espaços, cliente do Google fora do modo de teste, `Meta+Espaço` livre.

Conferências que a execução do M3 levantou (não dava para provar no Mac):

- QR do login: o `rsvg-convert` carrega o papel de parede de `/usr/share/wallpapers/...` dentro do SVG gravado em `/var/lib/novasce-login/`? Se o fundo sair sem o papel, copiar o papel para a mesma pasta do SVG.
- Sinal de senhas: o clique esquerdo abre o Bitwarden e o menu com o Cofre do time fica no clique direito (o `ksni` 0.2 não abre menu no clique esquerdo).
- Canto "atualização pronta" na Sede: 72 px de altura; com o motivo do botão em duas linhas o texto encosta na borda. Se incomodar na TV, subir para 88 px.
- Voz: preencher `docs/medicoes/voz.md` (Tarefa 35) antes de prometer "qualquer campo".
