# O Tenancy instalado

O Tenancy como programa (`com.novasce.Tenancy`, Flatpak), com o dia, o quadro, as sessões de IA e as notas. O código dele é o `Novasce/novasce-tenancy-instalavel`; aqui fica só como ele chega à máquina e quem o abre.

**Estado em 02/01/2027: ele ainda não vem na imagem.** O canal da casa existe e é assinado, mas só tem a sonda, um aplicativo de teste. Enquanto o Tenancy não for publicado nele, tudo abre a página na web, como antes.

## Como ele chega

Pela pré-instalação do Flatpak, a mesma do Chrome, do Obsidian e do Bitwarden: a imagem diz de onde vem e o que instalar, e a máquina instala sozinha ao ligar, para todas as contas, sem ninguém baixar nada.

| Peça | O que é |
|---|---|
| `build_files/tenancy/novasce.flatpakrepo` | O canal: o endereço e a chave pública que confere tudo o que vier de lá |
| `build_files/tenancy/novasce-tenancy.preinstall` | O pedido: o nome e o ramo |
| `novasce-aplicativos.service` | Quem ligou sem rede recebe os aplicativos da casa quando a internet voltar, sem reiniciar |
| `tests/canal-tenancy.sh` | Pergunta ao canal se já dá para ligar |

- **Por que não dentro da imagem:** o Flatpak mora no `/var`, que a imagem não leva. Compilar o aplicativo junto com o sistema dispensaria o canal, mas ele perderia a atualização própria e a caixa do Flatpak, e cada correção dele pediria uma versão do sistema.
- **Ele se atualiza com a casa:** o `uupd` atualiza os Flatpaks da máquina na mesma passada do sistema, no domingo. O próprio aplicativo também avisa e atualiza antes disso, se a pessoa quiser.
- **Assinatura:** pacote ou atualização sem a chave da casa é recusado, e a versão que estava continua.
- **Quem tirou, tirou:** se alguém desinstala, ele não volta sozinho.

## Como se liga

1. No repositório do aplicativo, publicar o Tenancy no canal (`publicar-linux`).
2. Aqui, `bash tests/canal-tenancy.sh` tem de dizer "Pode ligar".
3. Num PR, mover os dois arquivos juntos. Nada mais muda:

```bash
mkdir -p system_files/usr/share/flatpak/remotes.d
git mv build_files/tenancy/novasce.flatpakrepo system_files/usr/share/flatpak/remotes.d/
git mv build_files/tenancy/novasce-tenancy.preinstall system_files/usr/share/flatpak/preinstall.d/
```

O `tests/imagem.sh` passa a conferir os dois sozinho, e o `tests/cara.test.py` recusa um sem o outro.

Antes de ligar, decidir o que custa caro mudar depois:

- **O ramo.** O `publicar-linux` só publica no `teste`, e o pedido daqui acompanha. Trocar de ramo depois é instalar de novo em cada máquina.
- **A chave.** Ela vence em 27/10/2028, e o Flatpak copia a chave do arquivo só na primeira vez: pôr uma nova no arquivo não troca a das máquinas. A troca precisa de um passo próprio, antes do vencimento.

## Quem abre o quê

| Onde | Com ele instalado | Sem ele |
|---|---|---|
| Tenancy, na linha, na busca e no ícone da mesa padrão | o programa | a página, em janela própria |
| IA, na linha e na busca | o programa | Claude |
| Notas, na linha e na busca | o programa | Obsidian |

- Claude e Obsidian continuam na busca, pelo nome, e no menu do KDE. Abertos, aparecem em "Tudo".
- **IA e Notas trazem o programa na página em que ele estava.** Ele ainda não aceita que se diga a página ao abrir. Quando aceitar, muda só o `abrePorta` da linha e o `roda` da busca.
- A linha e a busca olham o que está instalado quando a pessoa entra: instalado depois, vale na entrada seguinte. O ícone da mesa padrão vale na hora.
- **Sem rede:** com ele instalado, as portas abrem o programa. Sem ele, abrem a página, que precisa de internet.

## O Meu dia de manhã

Quem abre é a `novasce-barra` (`src/manha.rs`), na página da web: o aplicativo ainda não aceita abrir numa página, e a conta dele pode não ter entrado. O interruptor é um só, no Começar e em Ajustes, A sua conta.

| Caso | O que acontece |
|---|---|
| Primeira entrada do dia (o dia vira às 5h) | abre uma vez. Entrar de novo, destrancar e acordar não abrem outra |
| Desligado pela pessoa | não abre nem usa a rede |
| Sem rede nenhuma | não tenta. Se a rede chega em até 10 minutos, abre |
| A internet ou o Tenancy só volta depois disso | um aviso com o botão "Abrir o Meu dia", uma vez, e nenhuma janela por cima do trabalho |
| Conta da Sala, e máquina que trabalha sozinha | nunca |

O dia se anota antes de abrir, em `~/.local/state/novasce/manha.json`. Sem onde anotar, nada abre: senão abriria a cada vez que a tela destranca. "Uma vez por dia" vale em cada computador.

## Na máquina de verdade

1. Conta nova, com a imagem que já traz os dois arquivos: `flatpak list --system --columns=application,origin | grep Tenancy` mostra `novasce`.
2. Com a cara nova: Tenancy, IA e Notas abrem o mesmo programa, e o traço fica só no Tenancy.
3. Na mesa padrão: o ícone Tenancy abre o programa.
4. Ligar com o Wi-Fi desligado, entrar e ligar o Wi-Fi: `systemctl status novasce-aplicativos` termina bem, e o que faltava aparece na entrada seguinte.
5. Entrar de manhã: o Meu dia abre uma vez. Trancar e destrancar: não abre de novo.
6. Na manhã seguinte, entrar sem Wi-Fi e ligar depois de 15 minutos: vem o aviso com o botão, e nenhuma janela.
7. Desligar em Ajustes, A sua conta: na manhã seguinte não abre.
8. Na máquina que trabalha sozinha, entrar numa conta: o Meu dia não abre.
