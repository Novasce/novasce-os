import type { Internet } from "@novasce/ui";
import type { ErroVisao } from "./tipos";

/** "Claude", "Claude e Codex", "Claude, Codex e Gemini". */
export const lista = (nomes: string[]) => (nomes.length < 2 ? nomes.join("") : `${nomes.slice(0, -1).join(", ")} e ${nomes[nomes.length - 1]}`);

/** A falha, e a promessa só quando ela vale: com a internet faltando, a volta dela continua sozinha. */
export const comVolta = (e: ErroVisao, i: Internet | null) => (e.tipo === "sem-internet" && i?.tem === false ? `${e.mensagem} Continua sozinho quando ela voltar.` : e.mensagem);
