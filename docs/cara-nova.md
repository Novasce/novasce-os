# Cara nova da mesa

Vem na imagem, desligada: a mesa padrão não muda para ninguém. Cada pessoa liga e desliga na própria conta, sem administrador.

| Quero | Comando |
|---|---|
| Ligar | `novasce-cara ligar` |
| Voltar à mesa de antes | `novasce-cara desligar` |
| Saber se está ligada | `novasce-cara estado` |
| Medir o gasto (uns 50 segundos) | `novasce-cara medir` |
| Tirar a cópia instalada só numa conta | `novasce-cara remover` |

Sem mesa na tela, entre por um terminal (Ctrl + Alt + F3), rode `novasce-cara desligar` e entre de novo.

## As peças

| Peça | Onde (`system_files/usr/share/`) |
|---|---|
| Fundo com a saudação e a frequência | `plasma/wallpapers/com.novasce.frequencia` |
| "Buscar ou pedir" e a tela de busca | `plasma/plasmoids/com.novasce.topo` |
| Linha de aplicativos | `plasma/plasmoids/com.novasce.linha` |
| Barras brancas | `plasma/desktoptheme/novasce-cara-nova` |
| Moldura das janelas | `kwin/decorations/kwin4_decoration_qml_novasce` |
| Cores | `color-schemes/NovasceCaraNova.colors` |
| Letras, com a licença ao lado | `fonts/novasce-cara-nova` |
| Ícones da linha e o desenho da mesa (`mesa.js`) | `novasce/cara-nova` |
| Ícones de pastas, arquivos, sinais e aplicativos | `icons/novasce-cara-nova` |

- `cara-nova/pecas.txt` é a lista única para a montagem, o pacote e a conferência; a do `novasce-cara` (`SHARE`) tem de ser igual, e o teste confere.
- Os shaders são `cara-nova/fita.vert` e `fita.frag`. `cara-nova/compilar.sh` gera os `.qsb` no estágio `apps`, com o Qt da mesma base: eles não entram no git.
- Letras: Inter Tight e Instrument Serif, as duas em SIL Open Font License 1.1, que permite redistribuir com o texto da licença junto. A letra do manual não tem licença de distribuição e não entra aqui.
- A bandeja e o relógio são os do KDE: os quatro sinais da casa aparecem como na mesa de hoje.
- Na linha e na busca, o Tenancy instalado (`com.novasce.Tenancy`, do Flatpak) passa na frente do Tenancy da web. Sem ele instalado, nada muda; instalado depois, vale na entrada seguinte.

## Os ícones da casa

Um tema de ícones na família dos sete da linha: grade de 24, traço de 1,35, pontas redondas, sem fundo. Cada ícone tem dois desenhos, o de 24 (serve de 22 para cima) e um à parte para 16. De 40 pixels para cima o de 24 sai com o traço de 1, para não pesar. As pastas têm um fundo verde bem claro de 23 para cima, para achar uma pasta de relance: é o verde da marca quase transparente, e nenhum outro ícone tem. Não trocar pela cor de destaque do esquema: no item selecionado ela vira a cor do traço e a pasta some num bloco cheio. A cor segue o esquema do KDE, e o que muda de um sinal para outro é a forma, nunca a cor.

| Quero | Onde |
|---|---|
| Mudar ou criar um desenho | `cara-nova/icones/desenhar.py`, e rodar `python3 -I cara-nova/icones/desenhar.py`: ele grava os SVG, que vão no git |
| Dar outro nome a um desenho, ou um tipo de arquivo novo | `APELIDOS` e `REGRAS` em `cara-nova/icones/nomes.py` |
| Ver todos juntos, a 16, 22, 32 e 64 | `python3 cara-nova/icones/folha.py folha.png` (precisa do PySide6) |
| Conferir numa máquina | `python3 -I cara-nova/icones/nomes.py --conferir /usr/share/icons/novasce-cara-nova` |

- **Os outros nomes não estão no git.** São uns 1.200 atalhos que o `nomes.py` cria na montagem e no `instalar.sh`, com o Breeze e os tipos de arquivo daquela máquina.
- **O KDE corta o nome antes de olhar o tema herdado.** Sem o atalho em `kde/`, `preferences-system-network` mostraria o nosso `preferences-system`. O `nomes.py` acha esses casos e devolve cada um ao Breeze; a montagem para se sobrar algum.
- **Marca dos outros não se redesenha.** WhatsApp, Claude, Chrome e os aplicativos do KDE com marca própria (Kate, Discover) mantêm o ícone deles. Arquivos e Ajustes têm o da casa, como já era na linha.
- **O logo continua o vetor oficial:** `novasce-logo` e `novasce-atualizacao` não estão no tema.
- **Brain e Espaços** têm desenho (`folder-novasce-brain` e `folder-novasce-espacos`), mas nada os põe nas pastas da pessoa ainda.
- Programa GTK já aberto pega os ícones na entrada seguinte. A tela de entrar não muda.

## A abertura: da máquina ligando até a mesa

São duas telas, e cada uma tem um dono. As duas mostram uma linha que conta o que já abriu, nunca o tempo que falta.

| Tela | De quem | Onde | Estado |
|---|---|---|---|
| Ligar (Plymouth): cata-vento verde no branco, a linha e a senha do disco | da máquina inteira | `plymouth/themes/novasce-cara-nova`, peças em `marca/plymouth-cara-nova` | na imagem e desligada |
| Carregar a mesa (KSplash) | de cada pessoa | `plasma/look-and-feel/com.novasce.caranova` | liga e desliga com o `novasce-cara` |

A tela de ligar não muda para ninguém sem a palavra de quem administra o repositório. Quando vier:

- **Em todas as máquinas, na próxima imagem:** `Theme=novasce-cara-nova` em `system_files/etc/plymouth/plymouthd.conf`; no `build_files/90-initramfs.sh` e no `tests/imagem.sh`, conferir o `novasce-cara-nova.script` no lugar do `novasce.script`; e tirar do `tests/imagem.sh` a linha "ligar da cara nova vem desligado".
- **Numa máquina só, para ver antes (não provado nesta forma):** `sudo plymouth-set-default-theme novasce-cara-nova && sudo rpm-ostree initramfs --enable` e reiniciar. Volta com `sudo plymouth-set-default-theme novasce && sudo rpm-ostree initramfs --disable`.

## Como liga e como volta

- `ligar` para o painel, copia os arquivos que vai mexer para `~/.local/state/novasce/cara/antes`, troca só as chaves listadas em `CHAVES` e `GRUPOS`, roda o `mesa.js` e confere que as três peças abriram. Se uma não abriu, volta na hora.
- `desligar` devolve essas chaves e os dois arquivos do painel. O que a pessoa mudou no resto enquanto a cara nova estava ligada continua valendo.
- Cada peça grava a hora em que abriu (`vivo`). A cada entrada, `novasce-cara vigiar` confere; se em um minuto falta alguma, a mesa de antes volta e a pessoa recebe um aviso. Duas quedas do painel em 10 minutos fazem o mesmo.
- Peça nova que a mesa não dispensa entra em `VIVAS` e grava o `vivo` no `Component.onCompleted`.

## Instalar numa conta só, sem imagem nova

`cara-nova/empacotar.sh PASTA` gera `novasce-cara-nova.tar.gz`, onde houver o `qsb` (um contêiner do Fedora serve). Na máquina:

```
tar xzf novasce-cara-nova.tar.gz && bash novasce-cara-nova/instalar.sh
```

Fica tudo em `~/.local`. Quando a imagem trouxer a cara nova, tire a cópia com `~/.local/bin/novasce-cara remover`: ela passa na frente da do sistema.

## O gasto medido

Mesa à parte na RTX 2060 (KWin 6.8.4 virtual, OpenGL ES da NVIDIA, 60 Hz), 30/12/2026. Processador em % de um núcleo; placa em % do nvidia-smi, só da mesa medida.

| Cena | 1920x1080 | 3840x2160 |
|---|---|---|
| Mesa parada | 0,2% e placa 0% | 0,3% e placa 0% |
| Frequência viva (painel + KWin) | 6% e placa 12% | 6% e placa 20% |
| Janela em tela cheia | 0,2% e placa 0% | não medido |

A frequência só fica viva uns 6 segundos depois que a pessoa chega; o resto do tempo é a linha de mesa parada.

## A tela de entrar

O Plasma Login Manager só aceita fundo, cores e ícones, e a cara nova fica dentro disso. O fundo vira a frequência, sem a saudação; o cartão do "Esqueceu a senha?" sai sozinho, sem papel, com contorno fino, e se põe por cima; as cores e a letra entram no `kdeglobals` da conta do greeter. O relógio e a caixa de senha continuam os do Plasma.

Ela é da máquina inteira, então vem desligada. Liga com `sudo novasce-cara entrada ligar`, só com a palavra de quem decide pela máquina, e volta com `sudo novasce-cara entrada desligar`, que devolve os dois arquivos byte a byte (`tests/cara.test.py`). O `ligar` grava a chave `/etc/novasce/entrada-cara-nova`, e o `novasce-login-qr` passa a desenhar também o `cartao.png`.

- Provado no ensaio de 30/12/2026, numa mesa virtual: o greeter e o fundo da imagem, com os arquivos que o `ligar` grava, mostram a frequência, o cartão e o relógio escuro.
- Não provado numa máquina de verdade: a tela de entrar real e a sincronia de cores da tela de login nas Configurações do KDE, que pode reescrever o `kdeglobals` do greeter.

## Armadilhas

- Barra de cima com 52 px ou mais quebra a bandeja do KDE em duas linhas (Plasma 6.8).
- O fundo só guarda configuração com `configuration.writeConfig()`; os aplicativos do painel guardam sozinhos.
- Sem o `ColorSchemeHash` certo no `kdeglobals`, o KDE refaz as cores na entrada seguinte, tingidas pelo destaque.
- O KWin 6.8 lê a moldura no grupo `org.kde.kdecoration2` do `kwinrc`.
- O `OnFailure` do systemd dispara a cada queda do painel, não só na última: por isso o `caiu` conta.
- Moldura com erro não deixa janela sem botão: o KWin cai na moldura padrão dele.
- A cara nova não entra na tela Tema global do KDE de propósito: por lá, o KDE troca a mesa sem guardar a de antes.
- A abertura da mesa (`com.novasce.caranova`) é um pacote de look-and-feel só com a abertura, porque o KSplash só acha tema assim. Ele aparece na tela de abertura do KDE; escolher por lá troca só a abertura, e ela fica até a pessoa escolher outra.
- O fundo da tela de entrar vai no `/etc/plasmalogin.conf`: o que fica em `/etc/plasmalogin.conf.d` perde para o `/usr/lib/plasmalogin/defaults.conf` do pacote (medido em 30/12/2026, Plasma 6.8.4).
