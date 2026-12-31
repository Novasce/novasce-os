import { useEffect, useRef, useState } from "react";
import "./frequencia.css";
import { criarPintor } from "./frequencia-gl";
import { movimentoReduzido } from "./movimento";
import { frequencia } from "./tokens";

export type FrequenciaProps = {
  /** Mudou (outro passo, outra tela), ela acorda de novo. Nunca ligar ao que a pessoa digita. */
  acorda?: string | number;
  className?: string;
};

/** O quanto ela anda, de 1 a 0, conforme o tempo desde que acordou. */
export function ritmo(ms: number): number {
  if (ms <= frequencia.acordadaMs) return 1;
  const k = Math.min(1, (ms - frequencia.acordadaMs) / frequencia.descansaMs);
  return (1 - k) * (1 - k);
}

/**
 * A frequência da casa: uma por janela, sempre no branco e sem texto por cima. Acorda quando a tela
 * chega, passa e descansa; descansando, nada é redesenhado. Sem WebGL, o lugar dela fica em branco.
 */
export function Frequencia({ acorda, className }: FrequenciaProps) {
  const tela = useRef<HTMLCanvasElement>(null);
  const momento = useRef(40);
  const [vez, setVez] = useState(0);

  useEffect(() => {
    const canvas = tela.current;
    if (!canvas) return;
    let pintor = criarPintor(canvas);
    if (!pintor) {
      canvas.dataset.estado = "sem-desenho";
      return;
    }
    let quadro = 0;
    let comeco = 0;
    let antes = 0;
    const passo = (agora: number) => {
      quadro = 0;
      comeco ||= agora;
      const anda = movimentoReduzido() || document.hidden ? 0 : ritmo(agora - comeco);
      momento.current += Math.min(0.1, antes ? (agora - antes) / 1000 : 0) * anda;
      antes = agora;
      pintor?.pintar(momento.current);
      canvas.dataset.estado = anda > 0 ? "acordada" : "descansando";
      if (anda > 0) quadro = requestAnimationFrame(passo);
    };
    const pedir = () => {
      quadro ||= requestAnimationFrame(passo);
    };
    const acordar = () => {
      if (document.hidden) return;
      comeco = 0;
      antes = 0;
      pedir();
    };
    const perdeu = (e: Event) => {
      e.preventDefault();
      pintor = null;
    };
    const voltou = () => setVez((v) => v + 1);
    const medidas = new ResizeObserver(pedir);
    medidas.observe(canvas);
    canvas.addEventListener("webglcontextlost", perdeu);
    canvas.addEventListener("webglcontextrestored", voltou);
    document.addEventListener("visibilitychange", acordar);
    acordar();
    return () => {
      cancelAnimationFrame(quadro);
      medidas.disconnect();
      canvas.removeEventListener("webglcontextlost", perdeu);
      canvas.removeEventListener("webglcontextrestored", voltou);
      document.removeEventListener("visibilitychange", acordar);
      pintor?.soltar();
    };
  }, [acorda, vez]);

  return (
    <div className={["nv-frequencia", className].filter(Boolean).join(" ")} aria-hidden="true">
      <canvas ref={tela} />
    </div>
  );
}
