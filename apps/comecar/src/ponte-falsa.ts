import type { Codigo, ErroVisao, Espera, EstadoTela, OrigemBrain, Tela } from "./tipos";

/** O Começar no navegador, sem Tauri. `?tela=` escolhe onde abre; `?falha=` faz a tentativa falhar e a seguinte dar certo. */
const base: EstadoTela = {
  tela: "passo1", passosFeitos: 0, pessoa: null, boasVindas: null, antesDoPasso1: true,
  espacos: [
    { slug: "studio", nome: "Studio", descricao: "o institucional da Novasce, todo o time participa", estado: "trazer" },
    { slug: "food", nome: "Food", descricao: "não é do seu setor no Tenancy", estado: "fora" },
  ],
  kitDisponivel: false, extras: { nuvem: false, senhas: false, voz: false }, manha: true,
  descobertas: { falou: true, pediuAjuda: false, achouNota: false, trocouAtalho: false },
  ias: [], iasInstaladas: [], claudeLigado: false, githubConfigurado: true, githubLogin: null, brainRepo: null, movimento: 1, sincronizar: null, googleConectado: false, vozQualquerCampo: true,
};
const pessoa = { firstName: "Luan", name: "Luan Exemplo", email: "luan@exemplo.com" };
const entrou = { passosFeitos: 1, antesDoPasso1: false, pessoa };
const comIa = { ...entrou, passosFeitos: 2, ias: ["claude"], iasInstaladas: ["claude"] };
const boasVindas = {
  firstName: "Luan",
  area: { nome: "Comercial", dono: "Ana Exemplo", url: "https://tenancy.exemplo/area" },
  primeiraTarefa: { titulo: "conhecer o produto por dentro", prazo: null, url: "https://tenancy.exemplo/tarefa" },
};
const trazido = base.espacos.map((e) => (e.estado === "trazer" ? { ...e, estado: "trazido" as const } : e));
const salvo = { estado: "salvo" as const, quando: null, progresso: null, mensagem: null };
const ABERTURAS: Record<Tela, Partial<EstadoTela>> = {
  "boas-vindas": { ...entrou, boasVindas },
  passo1: {},
  passo2: entrou,
  passo3: comIa,
  espacos: { ...comIa, githubLogin: "luan", brainRepo: "luan-brain" },
  "de-volta": { ...entrou, githubLogin: "luan", brainRepo: "luan-brain", espacos: trazido, googleConectado: true, sincronizar: { brain: salvo, documentos: { ...salvo, estado: "subindo", progresso: 62 } } },
  fim: { ...comIa, passosFeitos: 3, githubLogin: "luan", brainRepo: "luan-brain", espacos: trazido },
};

const params = new URLSearchParams(globalThis.location?.search ?? "");
const tela = (params.get("tela") ?? "passo1") as Tela;
let atual: EstadoTela = { ...base, ...ABERTURAS[tela], tela };
if (params.get("nova") === "antes") atual = { ...base, tela: "boas-vindas", boasVindas: { firstName: "Luan", area: null, primeiraTarefa: null } };

let falha = params.get("falha");
/** A rede fica fora por três tentativas, para dar tempo de ver a frase; o resto falha uma vez. */
let vezes = falha === "rede" ? 3 : 1;
const FALHAS: Record<string, ErroVisao> = {
  rede: { tipo: "sem-internet", mensagem: "Sem internet. Nada do que você já fez se perdeu." },
  vencido: { tipo: "recusado", mensagem: "O código venceu ou já foi usado. Peça outro." },
  instalacao: { tipo: "recusado", mensagem: "O Codex não terminou de instalar. Tente de novo." },
  github: { tipo: "recusado", mensagem: "A conexão foi recusada no GitHub. Nada foi conectado." },
  espacos: { tipo: "sem-permissao", mensagem: "O Studio não veio: a sua conta do GitHub ainda não tem acesso a ele. Peça ajuda e a Novasce libera." },
};
const falhar = (...quais: string[]) => {
  if (!falha || !quais.includes(falha)) return;
  const e = FALHAS[falha];
  vezes -= 1;
  if (vezes === 0) falha = null;
  throw e;
};
const demora = (ms = 400) => new Promise((r) => setTimeout(r, ms));
const mudar = (m: Partial<EstadoTela>) => { atual = { ...atual, ...m }; };

export const nada = async () => undefined;
export const estado = async () => atual;
export const boasVindasVista = async () => mudar({ tela: atual.pessoa ? "passo2" : "passo1" });
export const tenancyIniciar = async (): Promise<Codigo> => {
  await demora();
  return { codigo: "ABCD-EFGH", url: "https://tenancy.exemplo/os/entrar", intervalo: 1 };
};
let esperas = 0;
export const tenancyEsperar = async (): Promise<Espera> => {
  falhar("rede", "vencido");
  esperas += 1;
  if (esperas < 2 || params.get("parado")) return "pendente";
  mudar({ ...entrou, tela: "passo2" });
  return "pronto";
};
export const iaEscolher = async (ias: string[]) => mudar({ ias });
export const iaInstalar = async (ia: string) => {
  await demora(700);
  if (ia === "chatgpt") falhar("instalacao");
  mudar({ iasInstaladas: [...atual.iasInstaladas, ia] });
};
export const iaConcluir = async (ias: string[]) => mudar({ ias, tela: atual.passosFeitos === 3 ? "fim" : tela === "de-volta" ? "de-volta" : "passo3", passosFeitos: Math.max(2, atual.passosFeitos) });
export const iaLigarTenancy = async () => mudar({ claudeLigado: true });
export const githubIniciar = async (): Promise<Codigo> => {
  await demora();
  return { codigo: "4C2D-9KQX", url: "https://github.com/login/device", intervalo: 1 };
};
export const githubEsperar = async (): Promise<Espera> => {
  if (params.get("parado")) return "pendente";
  falhar("rede", "github");
  mudar({ githubLogin: "luan" });
  return "pronto";
};
export const brainCriar = async (): Promise<OrigemBrain> => {
  await demora(700);
  mudar({ tela: "espacos", brainRepo: "luan-brain" });
  return "modelo";
};
export const espacosTrazer = async (slugs: string[]) => {
  await demora(700);
  falhar("espacos");
  mudar({ tela: "fim", passosFeitos: 3, espacos: atual.espacos.map((e) => (slugs.includes(e.slug) ? { ...e, estado: "trazido" as const } : e)) });
};
export const espacosAgoraNao = async () => mudar({ tela: "fim", passosFeitos: 3 });
export const googleConectar = async () => { await demora(700); mudar({ googleConectado: true }); };
