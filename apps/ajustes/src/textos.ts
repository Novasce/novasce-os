import type { EstadoRede, Falha, Parte, Rede } from "./tipos";

export const NOME_DA_PARTE: Record<Parte, string> = { rede: "Rede", som: "Som", letra: "Letra", conta: "Conta", atualizacao: "Atualização", completos: "Completos" };

/** Cada linha tem no código o que a prova: `docs/sem-internet.md`. */
export function listasSemInternet(daSala: boolean): { continua: string[]; espera: string[] } {
  const continua = ["As notas e os documentos já baixados", "Falar em vez de digitar", "Os aplicativos instalados neste computador"];
  const espera = ["O Tenancy e a IA", "A cópia na nuvem", "O pedido de ajuda, que sai sozinho"];
  return daSala ? { continua: continua.slice(1), espera: [espera[0], espera[2]] } : { continua, espera };
}

export const hora = (ms: number) => new Date(ms).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });

export const semInternet = (r: EstadoRede | null) => r !== null && !r.internet.tem;

export function notaDaRede(r: Rede): string {
  if (r.conectada) return "Conectada";
  if (r.guardada) return "Senha já guardada";
  return { aberta: "Aberta, sem senha", senha: "Pede senha", outra: "Pede um cadastro" }[r.seguranca];
}

export const desatualizado = (em: number | null, f: Falha) => `${f.mensagem.split(". ")[0].replace(/\.$/, "")}. Aqui está o que valia às ${hora(em ?? Date.now())}.`;
