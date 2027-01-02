import type { Internet, QuemCuida } from "@novasce/ui";
import type { Acesso, De, EstadoAtualizacao, EstadoConta, EstadoLetra, EstadoMaquina, EstadoRede, EstadoSom, Falha, Nivel, Parte, Qual, Troca, Volta } from "./tipos";

/**
 * A tela no navegador, sem o Tauri: `?parte=som&cena=erro`. Dados de exemplo.
 * Cenas: normal, carregando, erro, vazio, sem-permissao, sem-rede, desatualizado.
 */
const q = new URLSearchParams(globalThis.location?.search ?? "");
const cena = q.get("cena") ?? "normal";
const pausa = (ms: number) => new Promise((r) => setTimeout(r, ms));

export const nada = async () => undefined;
export const um = async () => 1;
export const parteInicial = async (): Promise<Parte> => (q.get("parte") as Parte) ?? "rede";

const lidas = new Map<string, number>();
/** Responde como a cena manda: nunca, com falha, ou bem na primeira vez e com falha depois. */
async function ler<T>(nome: string, dados: T): Promise<T> {
  const vez = (lidas.get(nome) ?? 0) + 1;
  lidas.set(nome, vez);
  await pausa(20);
  if (cena === "carregando") return new Promise<T>(() => undefined);
  if (cena === "erro" || (cena === "desatualizado" && vez > 1))
    throw { tipo: "sem-servico", mensagem: "O serviço do computador não respondeu." } satisfies Falha;
  return structuredClone(dados);
}

const vazio = cena === "vazio";
const rede: EstadoRede = {
  internet: cena === "sem-rede"
    ? { tem: false, porque: (q.get("porque") as Internet["porque"]) ?? "wifi-mudo", desde: q.has("sem-hora") ? null : new Date().setHours(14, 5, 0, 0) / 1000, desdeQueLigou: q.has("ligou") }
    : { tem: true, porque: null, desde: null, desdeQueLigou: false },
  cabo: false,
  wifi: q.get("porque") === "wifi-desligado" ? "desligado" : "ligado",
  soDaConta: q.get("so-da-conta") === "sim",
  podeTrocar: cena !== "sem-permissao",
  daSala: q.has("sala"),
  redes: vazio
    ? []
    : [
        { id: "a", nome: "Casa Exemplo", sinal: 82, seguranca: "senha", conectada: cena !== "sem-rede" || !["sem-rede", "cabo-mudo"].includes(q.get("porque") ?? ""), guardada: true },
        { id: "b", nome: "Escritório Exemplo", sinal: 74, seguranca: "senha", conectada: false, guardada: true },
        { id: "c", nome: "Vizinho Exemplo", sinal: 60, seguranca: "senha", conectada: false, guardada: false },
        { id: "d", nome: "Café Exemplo", sinal: 44, seguranca: "aberta", conectada: false, guardada: false },
        { id: "e", nome: "Empresa Exemplo", sinal: 22, seguranca: "outra", conectada: false, guardada: false },
      ],
};
export const redeLer = () => ler("rede", rede);
/** No exemplo, a senha que entra é `exemplo123`. */
export async function redeTrocar(id: string, senha: string | null): Promise<Troca> {
  await pausa(500);
  const alvo = rede.redes.find((r) => r.id === id)!;
  if (alvo.seguranca === "outra") throw { tipo: "sem-permissao", mensagem: `${alvo.nome} pede um cadastro que só o painel completo faz.` } satisfies Falha;
  if (senha !== null && senha !== "exemplo123") throw { tipo: "senha", mensagem: `A senha de ${alvo.nome} não serviu. Você voltou para Casa Exemplo.` } satisfies Falha;
  rede.internet = { tem: true, porque: null, desde: null, desdeQueLigou: false };
  for (const r of rede.redes) r.conectada = r === alvo;
  alvo.guardada = true;
  return { nome: alvo.nome, daMaquina: alvo.seguranca === "senha" };
}

const som: EstadoSom = {
  volume: vazio ? 0 : 40,
  mudo: false,
  microfoneMudo: false,
  saidas: vazio
    ? []
    : [
        { id: "caixa", nome: "Alto-falantes do computador", emUso: true, ligado: true },
        { id: "fone", nome: "Fone de exemplo", emUso: false, ligado: true },
        { id: "tv", nome: "TV pelo HDMI", emUso: false, ligado: false },
      ],
  microfones: vazio
    ? []
    : [
        { id: "mic", nome: "Microfone do computador", emUso: true, ligado: true },
        { id: "mic2", nome: "Microfone do fone de exemplo", emUso: false, ligado: true },
      ],
  atalho: "Super + Espaço",
  falaEmQualquerCampo: true,
};
export const somLer = () => ler("som", som);
export const somVolume = async (valor: number) => void (som.volume = valor);
export const somCalar = async (microfone: boolean, mudo: boolean) => void (som[microfone ? "microfoneMudo" : "mudo"] = mudo);
export async function somTrocar(microfone: boolean, id: string): Promise<void> {
  await pausa(150);
  if (id === "tv") throw { tipo: "nao-deu", mensagem: "A saída não trocou: o aparelho pode ter sido desligado. Ficou o de antes." } satisfies Falha;
  for (const a of som[microfone ? "microfones" : "saidas"]) a.emUso = a.id === id;
}

const letra: EstadoLetra = { nivel: q.has("atrasada") ? "maior" : "normal", telas: vazio ? 0 : 2, atrasadas: q.has("atrasada") ? 1 : 0 };
export const letraLer = () => ler("letra", letra);
export async function letraMudar(nivel: Nivel): Promise<EstadoLetra> {
  await pausa(150);
  return { ...Object.assign(letra, { nivel, atrasadas: 0 }) };
}

const conta: EstadoConta = { nome: vazio ? "ana" : "Ana Exemplo", usuario: "ana", administra: false, daSala: cena === "sem-permissao", meuDia: true, perguntaIa: q.has("ia") ? q.get("ia") === "ligada" : null };
export const contaLer = () => ler("conta", conta);
export const contaMeuDia = async (ligado: boolean) => void (conta.meuDia = ligado);
/** `?parte=conta&ia` mostra o interruptor desligado, e `&ia=ligada`, ligado. */
export const contaPerguntaIa = async (ligado: boolean) => void (conta.perguntaIa = ligado);

/** A que trabalha sozinha: `?parte=maquina` ou `?sozinha`. */
export const trabalhaSozinha = async () => q.get("parte") === "maquina" || q.has("sozinha");
const maquina: EstadoMaquina = {
  nome: vazio ? null : "Oficina",
  email: vazio || q.has("sem-email") ? null : "maquina@exemplo.com",
  numero: "novasce-autonoma-3f2a",
  administra: cena !== "sem-permissao",
};
export const maquinaLer = () => ler("maquina", maquina);
export async function maquinaCuida(): Promise<QuemCuida> {
  if (cena === "carregando") return new Promise(() => undefined);
  if (cena === "sem-rede") return { cuida: { tipo: "sem-rede" }, noTenancy: null };
  return { cuida: vazio ? { tipo: "ninguem" } : { tipo: "pessoa", nome: "Ana Exemplo" }, noTenancy: "novasce-autonoma-3f2a" };
}
export async function maquinaGravar(nome: string, email: string): Promise<boolean> {
  await pausa(300);
  if (q.has("falha")) throw { tipo: "nao-deu", mensagem: "A senha de administrador não foi aceita, ou o pedido foi cancelado." } satisfies Falha;
  Object.assign(maquina, { nome, email: email || null });
  return email !== "";
}
const acesso = (qual: Qual, de: De, conta: string | null = null, sai = false, abre = true): Acesso => ({ qual, de, conta, sai, abre: abre && de !== "ninguem" });
const acessos: Acesso[] = [
  acesso("registro", "maquina"),
  acesso("git", "maquina", "maquina@exemplo.com", true, false),
  acesso("github-brain", "maquina"),
  acesso("github-agentes", "maquina"),
  acesso("claude", "pessoa", "ana@exemplo.com", true),
  acesso("codex", "nao-sei", null, true),
  acesso("email", "nao-sei", "caixa@exemplo.com"),
  acesso("drive", "ninguem"),
  acesso("bitwarden", "ninguem"),
  acesso("tailscale", "pessoa", "ana@exemplo.com"),
];
export async function maquinaAcessos(): Promise<Acesso[]> {
  await pausa(300);
  if (q.has("falha")) throw { tipo: "nao-deu", mensagem: "A senha de administrador não foi aceita, ou o pedido foi cancelado." } satisfies Falha;
  return structuredClone(acessos);
}
/** `&rodada`: os agentes estão trabalhando agora. */
export const maquinaRodada = async () => q.has("rodada");
export async function maquinaTirar(qual: Qual): Promise<Acesso[]> {
  await pausa(300);
  if (q.has("nao-sai")) throw { tipo: "nao-deu", mensagem: "O Claude não confirmou a saída. O acesso pode continuar aqui. Tente de novo." } satisfies Falha;
  Object.assign(acessos.find((a) => a.qual === qual)!, acesso(qual, "ninguem"));
  return structuredClone(acessos);
}

/**
 * A volta de versão: `&volta=nova` (já voltou), `pedida` ou `nenhuma`; `&dias=16` segurada; `&time` sem administrar;
 * `&fora`: ligou sem passar pelos Ajustes; `&so-la`: há conta que só existe na outra; `&prazo`: a busca volta sozinha;
 * `&avisos`, `&aberto` e `&recusa` mostram o que muda junto, o que está aberto e o sistema recusando.
 */
const voltou = q.get("volta") === "nova";
const volta: Volta = {
  situacao: vazio || q.get("volta") === "nenhuma" ? "nenhuma" : voltou ? "nova" : "antes",
  outra: vazio || q.get("volta") === "nenhuma" ? null : voltou ? "2026.11.28.1" : "2026.11.21.1",
  pedida: q.get("volta") === "pedida" || q.has("pedida"),
  segurada: voltou || q.has("so-la") ? Number(q.get("dias") ?? 0) : null,
  lembrar: voltou && Number(q.get("dias") ?? 0) >= 14,
  prazo: q.has("prazo"),
  contas: q.has("fora") ? `Ela ligou sem trazer as contas e as senhas. Valem as da ${voltou ? "2026.11.28.1" : "2026.11.21.1"}, e nada daqui vai por cima delas.` : q.has("so-la") ? "Há conta que só existe na 2026.11.21.1. Por isso a busca por versão nova espera alguém decidir." : null,
  administra: !q.has("time") && cena !== "sem-permissao",
  avisos: q.has("so-la") ? ["A conta cris só existe nela, e sai, com a senha trocada lá."] : q.has("fora") && q.has("pedida") ? ["Deixar como está também segura a busca."] : q.has("avisos") ? ["A 2026.12.28.1, que esperava para entrar, sai.", "Ela não tem a cara nova: a mesa volta à de antes.", "Ela não tem esta tela: a busca volta em 14 dias."] : [],
};
const atualizacao: EstadoAtualizacao = {
  atual: voltou ? "2026.11.21.1" : "2026.11.28.1",
  dias: q.has("antiga") ? 21 : 8,
  antiga: q.has("antiga"),
  pronta: vazio || q.has("antiga") || q.has("volta") ? null : { versao: "2026.12.28.1", importante: false, muda: "Exemplo: acha a impressora da sede sozinho.", custo: "Reiniciar leva uns 2 minutos, e nada fecha sem você mandar." },
  volta,
};
export const atualizacaoLer = () => ler("atualizacao", atualizacao);
export const versaoAberto = async (): Promise<string[]> => {
  await pausa(200);
  return q.has("aberto") ? ["A conta de bia está aberta por trás. Reiniciar fecharia os apps dessa pessoa.", "Um arquivo seu está subindo para a nuvem. Espere ele terminar."] : [];
};
export async function versaoTrocar(): Promise<void> {
  await pausa(600);
  if (q.has("recusa")) throw { tipo: "nao-deu", mensagem: "Faltou espaço no disco. Apague o que não usa e tente de novo. A máquina continua como estava." } satisfies Falha;
  Object.assign(volta, { pedida: true });
  atualizacao.pronta = null;
}
export async function versaoDeixar(): Promise<void> {
  await pausa(300);
  volta.pedida = false;
}
export async function versaoSoltar(): Promise<void> {
  await pausa(300);
  Object.assign(volta, { segurada: null, lembrar: false });
}
