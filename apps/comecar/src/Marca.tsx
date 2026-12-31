/** O quadradinho de marcado, sempre do mesmo tamanho. Quem lê a tela recebe o `aria-pressed` do botão. */
export const Marca = ({ ligada }: { ligada: boolean }) => <span className={`marcado ${ligada ? "sim" : ""}`} aria-hidden="true">{ligada ? "✓" : ""}</span>;
