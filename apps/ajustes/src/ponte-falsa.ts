import type { Internet } from "@novasce/ui";
import type { EstadoAtualizacao, EstadoConta, EstadoLetra, EstadoRede, EstadoSom, Falha, Nivel, Parte, Troca } from "./tipos";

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

const conta: EstadoConta = { nome: vazio ? "ana" : "Ana Exemplo", usuario: "ana", administra: false, daSala: cena === "sem-permissao", meuDia: true };
export const contaLer = () => ler("conta", conta);
export const contaMeuDia = async (ligado: boolean) => void (conta.meuDia = ligado);

const atualizacao: EstadoAtualizacao = {
  atual: "2026.12.20.1",
  dias: q.has("antiga") ? 21 : 8,
  antiga: q.has("antiga"),
  pronta: vazio || q.has("antiga") ? null : { versao: "2026.12.28.1", importante: false, muda: "Exemplo: acha a impressora da sede sozinho.", custo: "Reiniciar leva uns 2 minutos, e nada fecha sem você mandar." },
  anterior: vazio ? null : "2026.12.13.1",
};
export const atualizacaoLer = () => ler("atualizacao", atualizacao);
