/** "Claude", "Claude e Codex", "Claude, Codex e Gemini". */
export const lista = (nomes: string[]) => (nomes.length < 2 ? nomes.join("") : `${nomes.slice(0, -1).join(", ")} e ${nomes[nomes.length - 1]}`);
