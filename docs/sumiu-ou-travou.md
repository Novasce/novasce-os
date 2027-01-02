# Sumiu ou travou

A sede e a máquina que trabalha sozinha mandam um sinal por minuto ao Tenancy. Se elas somem, a casa fica sabendo em uns dez minutos, com a hora do último sinal. Quando voltam, a casa sabe a que horas.

## Como funciona

- O serviço é o `novasce-sinal-minuto` (`novasce-sinal minuto`, em `rust/crates/novasce-sinal/src/minuto.rs`). Liga no boot, sem ninguém entrar, e só nos papéis `sede` e `autonoma`. Na máquina de uma pessoa (`notebook`) ele não sobe.
- **Quem avisa as pessoas é o Tenancy.** A máquina só manda a foto; a que sumiu não tem como avisar.
- O sinal do dia (`novasce-sinal.timer`) continua igual, em todas as máquinas.
- Um pedido por vez, com prazo de 20 segundos, e mais 10 para achar o endereço do Tenancy. A pergunta sobre a rede tem 5: se o `novasce-internet` congelar, o serviço tenta mandar assim mesmo. O que atrasou não se repõe: o minuto seguinte manda a foto de agora.
- O papel só muda com a máquina reiniciada, e é no boot que a unidade decide. Se o papel mudar com o serviço de pé, ele sai sozinho em até um minuto.

| O que houve | O que o serviço faz | `situacao` |
|---|---|---|
| Tudo certo | manda a cada minuto | `mandando` |
| Nenhuma rede, ou o Wi-Fi desligado | não tenta; o `novasce-internet` avisa da volta, e o sinal sai na hora | `sem-rede` |
| Há rede e o Tenancy não responde | tenta uma vez por minuto | `sem-resposta` |
| O Tenancy recusa (403, 404, 429 e outras) | espera 1, 2, 4 e daí de 5 em 5 minutos, para uma recusa que passou não virar aviso de sumiço. Se a API pedir mais (`Retry-After`), espera o que ela pediu, até uma hora | `recusado` |
| O token não vale mais (401) | para. Volta em até um minuto depois de a máquina ser registrada de novo | `token-recusado` |
| A máquina nunca foi registrada | espera o registro | `sem-registro` |
| O arquivo do token não abre | diz por quê e confere de novo a cada minuto | `token-ilegivel` |

O registro ganha uma linha só quando a situação muda.

```bash
cat /run/novasce-sinal-minuto/estado.json
journalctl -u novasce-sinal-minuto -b
```

`desde` e `ultimaFoto` são segundos de 1970. O arquivo não tem segredo e some quando a máquina reinicia.

## Máquina com o programa instalado à mão

Vale para a máquina que já manda a foto por um coletor de fora da imagem. Crie o arquivo nela **antes de o serviço entrar na `main`**: mesclar na `main` já publica a versão, e a máquina a prepara sozinha no domingo.

```bash
sudo touch /etc/novasce/sem-coletor
```

Sem o arquivo, os dois mandam. E se o coletor antigo morrer, ninguém é avisado: o da imagem continua mandando, e para o Tenancy a máquina está de pé. O que só o antigo contava some sem ninguém notar.

Com o arquivo, o serviço não liga, e se estiver de pé sai em até um minuto. Para passar ao da imagem: desligar o programa antigo, apagar o arquivo e `sudo systemctl start novasce-sinal-minuto`.

## O que sai da máquina

Na foto: números, sim ou não, e três palavras fixas. Os tipos (`Foto`, `Saude` e `SessaoNaFoto`, em `novasce-core/src/contrato.rs`) não têm campo para texto livre, e `tests/processo.rs` confere o que chega do outro lado.

- **A saúde:** processadores, memória, reserva, espera por processador, memória e disco, temperatura e disco livre. O que não der para ler vai como `null`.
- **As sessões:** a rodada dos agentes, quando há uma, com o nome genérico "Agentes" e o estado `trabalhando`. Entre uma rodada e outra, a lista vai vazia.
- **Nunca:** texto de conversa, comando, caminho, nome de rede, endereço, nome da máquina ou conteúdo de tela.

Logo depois da foto vai o dia dela, noutro pedido: o título, quem mandou e uma linha de resultado de cada sessão que alguém anotou ([o dia dela](o-dia-dela.md)). Se esse pedido falha, o sinal segue igual; o campo `dia` do `estado.json` diz como ele foi.

A temperatura da placa NVIDIA vai como `null`: ela só sai pelo programa da NVIDIA, que precisa de acesso à placa. Sessão aberta à mão num terminal não é contada: para lê-la seria preciso entrar na conta da pessoa.

## Se travar

- **O serviço travou:** ele conta ao systemd que está vivo a cada minuto. Três minutos calado, o systemd o mata e liga de novo.
- **O sistema inteiro congelou:** o sinal para, e a casa fica sabendo. A máquina não reinicia sozinha. O temporizador de hardware, que faria isso, **não está ligado**: com a memória no limite, o sistema pode passar de um minuto sem responder e ainda se recuperar, e o temporizador reiniciaria a máquina no meio do trabalho. Só ligar depois de medir na máquina.

## Para a máquina voltar sozinha depois da luz

O sinal da volta depende de a máquina chegar até a rede. Três coisas ficam fora deste serviço:

1. No BIOS, ligar sozinha quando a energia volta (o nome varia: "Restore on AC Power Loss").
2. O disco abrir pelo TPM (roteiro, passo 12). Pedindo a senha, ela para nessa tela.
3. A rede ser da máquina, e não de uma conta (roteiro, passo 7.2b), ou cabo.

## O que ele alcança

Roda como root só para ler o token (`/var/lib/novasce/maquina.json`, 0600), sem nenhum poder de root além desse (`CapabilityBoundingSet=` vazio). Lê `/etc/novasce`, a config da imagem e os números de `/proc` e `/sys`. De `/var`, só vê a pasta do token e a do dia dela, e só para ler. O `/sysroot` e o `/ostree`, por onde o `/etc` e o `/var` de cada versão também aparecem, ficam fechados. O `shadow` não entra na lista do que se fecha: o SELinux não deixa o systemd cobri-lo, e o serviço não ligaria. A permissão dele (0000) já barra um root sem poder nenhum. Não vê as pastas das pessoas, os processos, as senhas de Wi-Fi nem as chaves de SSH. Só escreve em `/run/novasce-sinal-minuto`.
