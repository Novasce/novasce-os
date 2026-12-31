import type { EstadoRede, Falha, Parte, Rede } from "./tipos";

export const NOME_DA_PARTE: Record<Parte, string> = { rede: "Rede", som: "Som", letra: "Letra", conta: "Conta", atualizacao: "Atualização", completos: "Completos" };

export const CONTINUA = ["As notas e os documentos já baixados", "Falar em vez de digitar", "Os aplicativos"];
export const ESPERA = ["O Tenancy e a IA", "A cópia na nuvem", "O pedido de ajuda, que sai sozinho"];

export const hora = (ms: number) => new Date(ms).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });

/** "14:10", "ontem, 14:10" ou "29/12, 14:10". */
export function quando(ms: number, agora = Date.now()): string {
  const dia = (t: number) => new Date(t).setHours(0, 0, 0, 0);
  const dias = Math.round((dia(agora) - dia(ms)) / 86_400_000);
  if (dias <= 0) return hora(ms);
  if (dias === 1) return `ontem, ${hora(ms)}`;
  return `${new Date(ms).toLocaleDateString("pt-BR", { day: "2-digit", month: "2-digit" })}, ${hora(ms)}`;
}

export const semInternet = (r: EstadoRede | null) => r !== null && (r.internet === "nao" || r.internet === "so-rede");

/** `visto`: quando esta janela viu a internet cair. O sistema só sabe quando a rede inteira caiu. */
export function linhaSemInternet(r: EstadoRede, visto: number | null): string {
  const desde = r.semRedeDesde ? r.semRedeDesde * 1000 : visto;
  const comeco = desde ? `Desde ${quando(desde)}.` : "";
  const porque = r.internet === "so-rede" ? "A rede está ligada, mas não chega à internet." : "O computador está sem rede.";
  return [comeco, porque].filter(Boolean).join(" ");
}

export function notaDaRede(r: Rede): string {
  if (r.conectada) return "Conectada";
  if (r.guardada) return "Senha já guardada";
  return { aberta: "Aberta, sem senha", senha: "Pede senha", outra: "Pede um cadastro" }[r.seguranca];
}

export const desatualizado = (em: number | null, f: Falha) => `${f.mensagem} Aqui está o que valia às ${hora(em ?? Date.now())}.`;
