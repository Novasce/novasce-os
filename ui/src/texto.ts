/** Texto que chega pronto de um serviço com o ponto do meio: na tela, vira vírgula. */
export function semPontoDoMeio(texto: string): string {
  return texto.replace(/\s*\u00b7\s*/g, ", ");
}
