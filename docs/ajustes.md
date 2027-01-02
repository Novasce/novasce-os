# Os Ajustes da casa

Rede, som, letra, conta e atualização numa janela só. Roda como a pessoa e sem serviço ligado: lê quando a janela está aberta. Só duas partes pedem a senha de administrador: voltar de versão e a conta da máquina que trabalha sozinha, que é da máquina e não da pessoa.

- `novasce-ajustes` abre na Rede; `novasce-ajustes som` abre direto na parte (`rede`, `som`, `letra`, `conta`, `maquina`, `atualizacao`, `completos`). Com a janela aberta, ela vem para a frente naquela parte.
- O que funciona está em `rust/crates/novasce-ajustes` e em `apps/ajustes/src/leitura.ts`; a aparência, só em `apps/ajustes/src/estilo.css`.
- Ver no navegador: `VITE_PONTE=falsa npm exec -w apps/ajustes -- vite` e `?parte=som&cena=erro`. Cenas: `normal`, `carregando`, `erro`, `vazio`, `sem-permissao`, `sem-rede`, `desatualizado`.

## De onde sai cada parte

| Parte | Lê e muda por | Continua depois de reiniciar porque |
|---|---|---|
| Rede | NetworkManager, pelo D-Bus; desde quando falta internet, pelo `novasce-internet` (`docs/sem-internet.md`) | a rede fica gravada na máquina |
| Som | `pactl`, que fala com o PipeWire | o WirePlumber guarda volume e aparelho |
| Letra | `kscreen-doctor`: a escala de cada tela | o KWin guarda a escala |
| Conta | `id`, `getent` e `preferencias.json` | é a mesma preferência que o Começar grava |
| Perguntar à IA pela busca, em Conta, só com a cara nova ligada | `preferencias.json` | é por pessoa, e vem desligado (`docs/pedir-pela-busca.md`) |
| A máquina, só na que trabalha sozinha | `/etc/novasce/conta-da-maquina.json` e o Tenancy; muda pelo `novasce-helper`, com a senha de administrador | o arquivo é da máquina (`docs/conta-da-maquina.md`) |
| Atualização | `rpm-ostree status` e as notas, como a barra; voltar de versão, pelo `novasce-helper` (`docs/voltar-versao.md`) | reiniciar é o mesmo pedido da barra; a troca de versão fica na ordem do bootc |

## A rede

- Rede nova nasce só da conta (`permissions`) e volátil (`persist: volatile`): se não conectar, o NetworkManager a esquece. Se conectar, o `novasce-sinal-local` a passa para a máquina, o mesmo caminho do ícone do KDE.
- Enquanto é volátil, o perfil com a senha fica em `/run`, na memória e só do root. A casa não grava a senha em lugar nenhum: ela vai na mensagem do D-Bus e no socket do `novasce-sinal-local`.
- Se o serviço da máquina não responder, a rede fica guardada na conta, e a tela oferece "Guardar na máquina".
- Senha errada aparece como o aparelho em "pede senha" (estado 60). A tela derruba o pedido na hora, para o KDE não abrir a pergunta dele por cima, e volta para a rede de antes.
- Rede aberta fica só na conta: o `novasce-sinal-local` só guarda WPA2 e WPA3 com senha. Rede com cadastro (802.1X) e WEP abrem o painel completo.

## A letra

- É a escala da tela, e não a letra do KDE: a letra do KDE só vale na entrada seguinte, e o navegador não a segue.
- A escala de antes fica em `~/.local/state/novasce/letra.json`, por tela, para o Normal voltar exatamente a ela. Quem muda a escala pelo KDE manda: aquele tamanho passa a ser o Normal.
- Com mais de uma tela, os lugares são refeitos para elas continuarem encostadas.
