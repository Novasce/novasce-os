import type { Escolha, Marca, Nota, Qual, Versao } from "./tipos";

export const NOME: Record<Qual, string> = { brain: "Brain", espacos: "Espaços", documentos: "Documentos", downloads: "Downloads" };

export const TITULO: Record<Qual, [titulo: string, palavra: string, resumo: string]> = {
  brain: ["As suas notas", "notas", "Só suas, guardadas no seu GitHub."],
  espacos: ["Os espaços do time", "time", "As pastas das áreas, trazidas do GitHub."],
  documentos: ["Os seus documentos", "documentos", "Guardados no seu Google Drive."],
  downloads: ["O que você baixou", "baixou", "Só neste computador."],
};

export const MARCA: Record<Marca, string> = {
  salvo: "Salvo",
  subindo: "Subindo",
  "espera-rede": "Espera a rede",
  "duas-versoes": "Duas versões",
  "so-aqui": "Só aqui",
  "nao-sei": "Não sei",
};

/** "às 14:02", "ontem às 14:02" ou "em 28/12 às 09:00". */
export function quando(ms: number, agora = Date.now()): string {
  const hora = new Date(ms).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  const dia = (t: number) => new Date(t).setHours(0, 0, 0, 0);
  const dias = Math.round((dia(agora) - dia(ms)) / 86_400_000);
  if (dias <= 0) return `às ${hora}`;
  if (dias === 1) return `ontem às ${hora}`;
  return `em ${new Date(ms).toLocaleDateString("pt-BR", { day: "2-digit", month: "2-digit" })} às ${hora}`;
}

/** O que esta versão tem de diferente: o rótulo e, se houver, a linha da nota. */
export function diferenca(v: Versao): { rotulo: string; linha: string | null } {
  if (!v.daParaLer) return { rotulo: "Não dá para mostrar a diferença aqui.", linha: null };
  if (v.linha) return { rotulo: "A linha que muda", linha: v.linha };
  if (v.falta) return { rotulo: "Nesta falta a linha", linha: v.falta };
  return { rotulo: "O texto é o mesmo das outras.", linha: null };
}

export const eMais = (n: number) => (n <= 0 ? "" : n === 1 ? "e mais 1 linha" : `e mais ${n} linhas`);

const QUANTAS = ["", "", "As duas", "As três", "As quatro", "As cinco"];
export const todas = (n: number) => QUANTAS[n] ?? "Todas";
export const viram = (n: number) => `${todas(n)} viram ${{ 2: "duas", 3: "três", 4: "quatro", 5: "cinco" }[n] ?? n} notas, lado a lado.`;

export const historico = (n: number) => (n > 2 ? "As outras continuam no histórico do brain." : "A outra continua no histórico do brain.");

export function feito(nota: Nota, e: Escolha): string {
  const n = nota.versoes.length;
  if (e.tipo === "todas") return `Pronto. ${viram(n)}`;
  const qual = nota.versoes.find((v) => v.caminho === e.caminho)?.titulo ?? "";
  return `Pronto. Ficou ${qual.charAt(0).toLowerCase()}${qual.slice(1)}. ${historico(n)}`;
}
