/** Cores da marca (manual de dezembro de 2026), as mesmas do tokens.css (o teste confere). */
export const cores = {
  branco: "#FFFFFF",
  verde: "#00666C",
  preto: "#060808",
  chumbo: "#3A4245",
  /** Derivadas das quatro: estado de botão, escolha, linha e texto desligado. As mesmas da mesa. */
  verdeFundo: "#00545A",
  verdeEscolha: "#DAEAEB",
  verdeSuave: "#EBF3F4",
  chumbo70: "#757B7D",
  chumbo20: "#D8D9DA",
  desligado: "#6B7578",
  superficie: "#F5F7F7",
  /** Estados: certo é o verde da casa. */
  alerta: "#825A14",
  erro: "#962828",
} as const;

/** Movimento da casa: uma curva, troca de estado e o que entra ou sai. */
export const movimento = {
  curva: "cubic-bezier(.2, .7, .2, 1)",
  trocaMs: 160,
  entraMs: 200,
  passoMs: 240,
} as const;

/** A frequência acorda, passa e descansa: nestes tempos, os mesmos do fundo da mesa. */
export const frequencia = { acordadaMs: 4000, descansaMs: 2500 } as const;
