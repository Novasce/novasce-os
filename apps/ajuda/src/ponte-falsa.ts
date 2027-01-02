import { RECOMENDADOS } from "@novasce/ajuda";
import type { Internet } from "@novasce/ui";
import type { Esqueci, Loja, MeuPedido, MeusPedidos, MotivoDaLoja, Novidade, PreparoPedido, ResultadoPedido, TelaInicial } from "./tipos";

const q = new URLSearchParams(globalThis.location?.search ?? "");
export const nada = async () => undefined;
export const zero = async () => 0;
export const um = async () => 1;
/** `?rede=fora` ou `?resultado=guardado`: sem internet. Com `&volta=3000`, ela volta depois desse tempo. */
const TEM: Internet = { tem: true, porque: null, desde: null, desdeQueLigou: false };
let agora: Internet = q.get("rede") === "fora" || q.get("resultado") === "guardado" ? { ...TEM, tem: false, porque: "sem-rede", desde: new Date().setHours(14, 5, 0, 0) / 1000 } : TEM;
const ouvintes = new Set<(i: Internet | null) => void>();
if (!agora.tem && q.has("volta")) setTimeout(() => { agora = TEM; ouvintes.forEach((f) => f(TEM)); }, Number(q.get("volta")));
export const internet = async () => agora;
export const aoMudarInternet = (f: (i: Internet | null) => void) => { ouvintes.add(f); return () => void ouvintes.delete(f); };
export const telaInicial = async (): Promise<TelaInicial> => ({ modo: (q.get("modo") as TelaInicial["modo"]) ?? "central", tela: q.get("tela") ?? "comecar", detalhe: null });

/** Uma tela inventada, para o retrato de exemplo. */
const RETRATO = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 900"><path fill="#D8D9DA" d="M0 0h1600v900H0z"/><path fill="#fff" d="M180 120h1240v660H180z"/><path fill="#060808" d="M180 120h1240v56H180z"/><path fill="#757B7D" d="M240 250h420v34H240zM240 330h880v22H240zM240 380h760v22H240zM240 430h820v22H240z"/><path fill="#962828" d="M240 520h540v90H240z"/></svg>')}`;
export const prepararPedido = async (): Promise<PreparoPedido> => ({ maquina: "Notebook de exemplo", versao: "2026.12.30.1", conta: null, retrato: q.get("retrato") === "sem" ? null : { id: 1, imagem: RETRATO } });

const espera = (ms: number) => new Promise((r) => setTimeout(r, ms));
export const guardado = async (): Promise<ResultadoPedido> => agora.tem ? { tipo: "enviado", numero: "#131", mensagem: null, id: null } : ({ tipo: "guardado", numero: null, mensagem: null, id: "a1" });
export const enviarPedido = async (texto: string): Promise<ResultadoPedido> => {
  await espera(Number(q.get("demora") ?? 0));
  if (!agora.tem) return guardado();
  if (q.get("resultado") === "recusado") return { tipo: "recusado", numero: null, mensagem: "Exemplo de motivo.", id: null };
  pedidos.unshift(pedido({ id: "t131", numero: "#131", texto }));
  return { tipo: "enviado", numero: "#131", mensagem: null, id: null };
};

const pedido = (p: Partial<MeuPedido>): MeuPedido => ({ id: "", numero: null, texto: "", estado: "chegou", respostas: [], perguntar: false, perguntaAberta: false, ate: null, talvez: [], motivo: null, ...p });
const pedidos: MeuPedido[] = q.get("pedidos") === "nenhum" ? [] : [
  pedido({ id: "a1", texto: "O projetor da sala de reunião não liga.", estado: "espera-rede" }),
  pedido({ id: "t130", numero: "#130", texto: "A impressora não aparece na lista.", estado: "respondido", perguntar: true, ate: "2026-12-30T11:00:00Z", respostas: [{ texto: "A impressora foi adicionada de novo. Tente imprimir uma página.", jaTentada: false }] }),
  pedido({ id: "t129", numero: "#129", texto: "O som some quando ligo o fone.", estado: "reaberto", respostas: [{ texto: "Troque a saída de som para o fone, no ícone do alto-falante.", jaTentada: true }] }),
  pedido({ id: "t128", numero: "#128", texto: "Preciso de um programa para abrir planilhas.", estado: "chegou" }),
  pedido({ id: "t127", numero: "#127", texto: "A tela ficou pequena depois da atualização.", estado: "resolvido", respostas: [{ texto: "Ajustamos o tamanho da tela.", jaTentada: false }] }),
  ...(q.get("pedidos") === "todos" ? [
    pedido({ id: "a2", texto: "O teclado troca as letras.", estado: "conferir", talvez: [{ ticketId: "t126", numero: "#126", titulo: "Teclado" }] }),
    pedido({ id: "a3", texto: "Não consigo abrir um arquivo.", estado: "recusado", motivo: "Exemplo de motivo." }),
    pedido({ id: "t125", numero: "#125", texto: "O computador esquenta.", estado: "respondido", perguntaAberta: true, respostas: [{ texto: "Isso acontece com o computador na tomada?", jaTentada: false }] }),
  ] : []),
];
export const meusPedidos = async (): Promise<MeusPedidos> => ({ pedidos: pedidos.map((p) => ({ ...p })), emDia: agora.tem });
export const responderPedido = async (id: string, resolveu: boolean) => {
  if (!agora.tem) throw "Sem internet. Toque de novo quando ela voltar.";
  const p = pedidos.find((x) => x.id === id)!;
  Object.assign(p, { estado: resolveu ? "resolvido" : "reaberto", perguntar: false, respostas: p.respostas.map((r) => ({ ...r, jaTentada: !resolveu })) });
};

export const ditado = async () => "texto ditado de exemplo";
/** `?rede=fora`, `?falha=rede|espaco|outro`, `?bitwarden=sem` e `?demora=` (em ms) mostram cada estado da Loja. */
const presentes = new Set(["org.libreoffice.LibreOffice", ...(q.get("bitwarden") === "sem" ? [] : ["com.bitwarden.desktop"])]);
const emCurso = new Map<string, MotivoDaLoja | null>();
export const loja = async (): Promise<Loja> => ({
  rede: q.get("rede") !== "fora",
  aplicativos: RECOMENDADOS.map(({ flatpak: id }) => ({ id, estado: presentes.has(id) ? "instalado" : emCurso.get(id) === null ? "instalando" : "disponivel", motivo: emCurso.get(id) ?? null })),
});
export const lojaInstalar = async (id: string) => {
  emCurso.set(id, null);
  setTimeout(() => {
    const falha = q.get("falha") as MotivoDaLoja | null;
    if (falha) return void emCurso.set(id, falha);
    emCurso.delete(id);
    presentes.add(id);
  }, Number(q.get("demora") ?? 1500));
};
export const lojaCompleta = async () => {
  if (q.get("completa") === "sem") throw "nenhuma loja instalada";
};
export const esqueci = async (): Promise<Esqueci> => ({ svg: '<svg xmlns="http://www.w3.org/2000/svg" width="156" height="156"></svg>', titulo: "Esqueceu a senha?", linha: "Só quem administra troca a senha deste computador. Aponte o celular para o código: ele abre um chamado no Tenancy já dizendo que é o notebook de exemplo." });
export const novidades = async (): Promise<Novidade[]> => [{ versao: "1.0.4", linha: "Exemplo de novidade." }];
