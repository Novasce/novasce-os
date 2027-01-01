# A janela Nuvem

O que está salvo, o que está subindo e o que tem problema, em quatro pastas: Brain, Espaços, Documentos e Downloads. E "Qual fica?", para a nota que mudou em dois lugares. Roda como a pessoa, sem senha de administrador. Não troca o gerenciador de arquivos do KDE: tocar num item o mostra lá.

- `novasce-nuvem` abre no Brain; `novasce-nuvem duas-versoes` abre na primeira nota que espera. É o que o sinal da barra faz quando há uma.
- O que funciona está em `rust/crates/novasce-sincronizar` (`pastas.rs`, `versoes.rs`); a aparência, só em `apps/nuvem/src/estilo.css`.
- Ver no navegador: `VITE_PONTE=falsa npm exec -w apps/nuvem -- vite` e `?cena=duas&nota=sim`. As cenas estão no alto do `ponte-falsa.ts`.

## De onde sai cada estado

| Pasta | "Salvo" quer dizer | Quem envia |
|---|---|---|
| Brain | o git compara com o que está no GitHub, e é igual | `novasce-sincronizar`, de 3 em 3 minutos |
| Espaços | idem, um estado por espaço | ninguém: o que muda neles aparece como "Só aqui" |
| Documentos | tamanho e hora iguais aos que o rclone anotou na última cópia que terminou (`~/.cache/rclone/bisync/*.path1.lst`) | `novasce-sincronizar`, com o `rclone bisync` |
| Downloads | nunca: tudo é "Só aqui" | ninguém |

- **"Só aqui" e "Não sei"** existem além dos quatro do desenho. O primeiro é o arquivo que não vai subir (parece ter senha, está fora da cópia, ou a pasta não vai para a nuvem). O segundo é a falta de resposta.
- **O serviço está de pé?** Ele segura a trava de `~/.local/state/novasce/sincronizar.vivo`, que se solta sozinha se ele cair. Calado por 30 minutos também não vale. Sem ele, o que falta subir é "Não sei".
- Um documento que acabou de ter conflito pode aparecer como "Subindo" por uma volta a mais: o rclone só o anota de novo na cópia seguinte.

## A nota com duas versões

Quando a nota muda em dois lugares, a versão que veio do GitHub fica com o nome dela e a deste computador vira "nota (nome-do-computador).md" ao lado. Uma terceira vira "nota (nome-do-computador 2).md".

- **Quem diz que são versões é o histórico:** a junção que criou a cópia. Não há lista à parte, outro computador vê a mesma pergunta, e uma nota sua chamada "Plano (rascunho).md" não vira pergunta.
- **De onde veio** sai da mensagem do commit: "Salvo de NOME em ...". O celular é reconhecido se a mensagem ou o autor disser celular, iphone, ipad, android ou mobile. Sem pista, "A de outro lugar".
- **A escolha:** `versoes::escolher` confere que as versões são as que a tela mostrou, garante que cada uma está num commit com o mesmo conteúdo e só então mexe na pasta, por troca de nome (`renameat2`). Mudou no caminho, nada sai.
- **"As duas"** dá à cópia o nome de nota ("Plano 2.md"). É isso que faz a pergunta não voltar.
- **Documentos não têm "Qual fica?":** não há histórico de commits ali, então nada garante a versão que sairia. O par aparece como "Duas versões" e abre em Arquivos, com os dois lado a lado. Só se reconhece a cópia feita por este computador.

## Refazer a cópia dos Documentos do zero

Só quando o rclone pede de verdade (`PEDE_DO_ZERO`, em `documentos.rs`) ou não há anotação nenhuma. A falha passageira também escreve "--resync" ("retryable without --resync"), e da que parou no meio o `--recover` dá conta: medido no rclone 1.76.1, o da imagem.

Ao refazer, o rclone não sabe o que mudou de cada lado. A versão mais nova vence, e a outra fica ao lado como "arquivo.nome-do-computador20261231130500.pdf", com a data e a hora. O padrão do `--resync` seria a daqui passar por cima da mais nova do Drive. Arquivo apagado enquanto a anotação faltava volta.

`tests/documentos_com_rclone.rs` prova isso com o rclone de verdade entre duas pastas. O CI não tem o rclone, e lá ele não roda.

## Armadilhas

- A janela e o serviço mexem na mesma pasta: um de cada vez, pela trava `.git/novasce.vez` (`git::pegar_vez`).
- Lista de arquivos do git se lê com `-z`. Sem isso, "reunião.md" chega como `"reuni\303\243o.md"`: foi o que travava o brain inteiro num conflito com acento.
- Todo comando do git sai com `GIT_LITERAL_PATHSPECS=1`: "plano [1].md" é um nome, não um padrão.
- **Junção começada à mão e largada por 10 minutos** se desfaz (`desfazer_abandonada`). Antes, tudo o que difere da junção automática fica ao lado, em "nota (no meio da junção).md": a nota já resolvida com `git add` não é commit nenhum, e o `git merge --abort` a apagaria. A nota nova volta com o nome dela. Se o git se recusa a desfazer (alguém escreveu depois do `git add`), nada muda e nenhuma cópia nasce: a pasta espera quem começou, e a barra diz que outro programa está mexendo no brain.
- A junção se monta com `git merge-tree --write-tree` (git 2.38 ou mais novo) e chega à pasta com `merge --ff-only`. Não voltar para o `git merge` na pasta: fechado no meio, ele deixa as marcas do git dentro da nota, e a volta seguinte as enviava.
