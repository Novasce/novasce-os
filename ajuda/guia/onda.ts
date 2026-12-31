import { criarPintor } from "../../ui/src/frequencia-gl";
import { frequencia } from "../../ui/src/tokens";

/** A frequência do guia: o mesmo desenho e os mesmos tempos das telas. Acorda ao abrir, passa e descansa. */
const canvas = document.querySelector<HTMLCanvasElement>(".onda canvas");
const pintor = canvas && criarPintor(canvas);
if (canvas && pintor) {
  const parada = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let comeco = 0;
  let antes = 0;
  let momento = 40;
  const passo = (agora: number) => {
    comeco ||= agora;
    const falta = Math.min(1, Math.max(0, 1 - (agora - comeco - frequencia.acordadaMs) / frequencia.descansaMs));
    const anda = parada ? 0 : falta * falta;
    momento += Math.min(0.1, antes ? (agora - antes) / 1000 : 0) * anda;
    antes = agora;
    pintor.pintar(momento);
    if (anda > 0) requestAnimationFrame(passo);
  };
  requestAnimationFrame(passo);
  new ResizeObserver(() => pintor.pintar(momento)).observe(canvas);
}
