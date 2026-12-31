import type { Escolha, Falha, ItemPasta, Marca, Nota, Pasta, Qual, Vista } from "./tipos";

/**
 * A tela no navegador, sem o Tauri: `?pasta=brain&cena=duas`. Dados de exemplo.
 * Cenas: salvo, duas, tres, imagem, subindo, sem-rede, senha, nao-sei, vazio, sem-pasta, mil, carregando, erro.
 * `&nota=sim` abre na pergunta; `&falha=mudou` faz a primeira escolha falhar.
 */
const q = new URLSearchParams(globalThis.location?.search ?? "");
const cena = q.get("cena") ?? "duas";
const pausa = (ms: number) => new Promise((r) => setTimeout(r, ms));

export const nada = async () => undefined;
export const movimento = async () => 1;

const NOTA = "reuniões/Pauta de quinta.md";
let resolvida = false;
const emDuvida = () => ["duas", "tres", "imagem"].includes(cena) && !resolvida;
export const perguntaInicial = async () => (q.has("nota") ? NOTA : null);

const item = (caminho: string, marca: Marca, ePasta = false): ItemPasta => {
  const i = caminho.lastIndexOf("/");
  return { caminho, nome: caminho.slice(i + 1), dentroDe: i < 0 ? null : caminho.slice(0, i), ePasta, marca };
};

const BRAIN = [item("clientes", "salvo", true), item("ideias", "salvo", true), item("reuniões", "salvo", true), item("Compras da casa.md", "salvo"), item("Leituras de janeiro.md", "salvo"), item("Plano do ano.md", "salvo")];
const FALTA: Partial<Record<string, [Marca, string]>> = {
  subindo: ["subindo", "Subindo 1 arquivo. Pode continuar trabalhando."],
  "sem-rede": ["espera-rede", "Sem internet desde 14:05. O que mudar aqui sobe quando ela voltar."],
  senha: ["so-aqui", "Plano do ano.md parece ter uma senha e ficou só neste computador."],
  "nao-sei": ["nao-sei", "Não sei se está tudo salvo: a cópia não responde desde 14:05."],
};

function brain(): Pasta {
  if (cena === "mil") return { existe: true, foraDaLista: 0, frase: "Tudo salvo. Última cópia às 14:05.", itens: Array.from({ length: 1000 }, (_, n) => item(`Nota de exemplo ${String(n + 1).padStart(4, "0")}.md`, "salvo")) };
  if (emDuvida())
    return {
      existe: true, foraDaLista: 0, frase: "Uma nota do Brain tem duas versões. Ela espera você, sem pressa.",
      itens: [item(NOTA, "duas-versoes"), ...BRAIN.map((i) => (i.nome === "reuniões" ? { ...i, marca: "duas-versoes" as const } : i))],
    };
  const falta = FALTA[cena];
  if (falta) return { existe: true, foraDaLista: 0, frase: falta[1], itens: [item("Plano do ano.md", falta[0]), ...BRAIN.slice(0, -1)] };
  return { existe: true, foraDaLista: 0, frase: "Tudo salvo. Última cópia às 14:05.", itens: resolvida || cena !== "vazio" ? BRAIN : [] };
}

export async function pastaLer(qual: Qual): Promise<Pasta> {
  await pausa(20);
  if (cena === "carregando") return new Promise(() => undefined);
  if (cena === "erro") throw { tipo: "nao-deu", mensagem: "O brain não respondeu." } satisfies Falha;
  if (cena === "sem-pasta") return { existe: false, foraDaLista: 0, itens: [], frase: "O brain ainda não foi criado. Abra o Começar." };
  if (qual === "brain") return brain();
  if (qual === "espacos") return { existe: true, foraDaLista: 0, itens: [item("Exemplo", "salvo", true), item("Oficina", "so-aqui", true)], frase: "Um espaço tem mudança só neste computador. Ela não sobe sozinha." };
  if (qual === "documentos") return { existe: true, foraDaLista: 0, itens: [item("Contas/Planilha de dezembro.xlsx", "subindo"), item("Contas", "subindo", true), item("Carta de apresentação.odt", "salvo"), item("Foto do quintal.jpg", "salvo")], frase: "Subindo 1 arquivo. Pode continuar trabalhando." };
  return { existe: true, foraDaLista: 0, itens: [item("instalador.zip", "so-aqui"), item("recibo.pdf", "so-aqui")], frase: "Downloads não vai para a nuvem. O que for para guardar, mude para Documentos." };
}

const hoje = (h: number, m: number) => new Date().setHours(h, m, 0, 0);
export async function notaLer(nota: string): Promise<Nota | null> {
  await pausa(20);
  if (!emDuvida()) return null;
  const imagem = cena === "imagem";
  const v = (caminho: string, titulo: string, quando: number, linha: string, mais = 0) => ({ caminho, hash: titulo, titulo, quando, linha: (imagem ? null : linha) as string | null, falta: null as string | null, mais, daParaLer: !imagem });
  const versoes = [
    v("reuniões/Pauta de quinta (notebook-exemplo).md", "A deste computador", hoje(14, 2), "Levar a planilha impressa e chegar às 9h."),
    v(NOTA, "A do celular", hoje(13, 40), "Levar a planilha no computador. Começa às 9h30, na sala do fundo, com café antes para quem vier de longe.", 2),
  ];
  if (cena === "tres") versoes.push({ ...v("reuniões/Pauta de quinta (sede).md", "A da sede", hoje(11, 15), ""), linha: null, falta: "Confirmar quem vem até quarta." });
  return { caminho: nota, versoes };
}

let falhou = false;
export async function notaEscolher(_nota: string, _vistas: Vista[], _escolha: Escolha): Promise<void> {
  await pausa(400);
  if (q.get("falha") && !falhou) {
    falhou = true;
    throw { tipo: "mudou", mensagem: "A nota mudou agora há pouco. Nada saiu da pasta: olhe de novo e escolha." } satisfies Falha;
  }
  resolvida = true;
}
