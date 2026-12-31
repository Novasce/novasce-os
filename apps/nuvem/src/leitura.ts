import { useCallback, useEffect, useRef, useState } from "react";
import type { Falha } from "./tipos";

/** Ler de tempos em tempos, sem nada de aparência. Os Ajustes leem do mesmo jeito. */

export function comoFalha(e: unknown): Falha {
  if (e && typeof e === "object" && "mensagem" in e) return e as Falha;
  return { tipo: "nao-deu", mensagem: "Não deu certo. Nada mudou." };
}

export type Leitura<T> = {
  /** O último que veio. `undefined` enquanto a primeira leitura não chega. */
  dados: T | undefined;
  falha: Falha | null;
  reler: () => Promise<void>;
};

const FALSA = import.meta.env.VITE_PONTE === "falsa";

/**
 * Lê ao abrir, ao voltar para a janela e a cada `cada` ms, contados do fim da leitura anterior. Uma
 * pasta enorme, que demora a ler, é lida menos vezes. Escondida, a janela não lê nada.
 */
export function useLeitura<T>(ler: () => Promise<T>, cada: number): Leitura<T> {
  const [estado, setEstado] = useState<{ de: unknown; texto: string; dados: T | undefined; falha: Falha | null }>({ de: null, texto: "", dados: undefined, falha: null });
  const vez = useRef(0);
  const lendo = useRef(false);
  const relogio = useRef<ReturnType<typeof setTimeout>>(undefined);

  // Só a leitura mais nova conta: uma antiga que demorou não desfaz na tela o que acabou de mudar.
  const reler = useCallback(async () => {
    const minha = (vez.current += 1);
    clearTimeout(relogio.current);
    lendo.current = true;
    const comeco = performance.now();
    try {
      const dados = await ler();
      if (minha === vez.current) {
        const texto = JSON.stringify(dados) ?? "";
        // Nada mudou: a tela não se redesenha.
        setEstado((a) => (a.de === ler && a.texto === texto && !a.falha ? a : { de: ler, texto, dados, falha: null }));
      }
    } catch (e) {
      if (minha === vez.current) setEstado((a) => ({ ...(a.de === ler ? a : { texto: "", dados: undefined }), de: ler, falha: comoFalha(e) }));
    }
    if (minha !== vez.current) return;
    lendo.current = false;
    const demorou = performance.now() - comeco;
    const marcar = () => {
      relogio.current = setTimeout(() => (document.hidden ? marcar() : void reler()), Math.max(FALSA ? 400 : cada, demorou * 20));
    };
    marcar();
  }, [ler, cada]);

  useEffect(() => {
    void reler();
    const voltou = () => {
      if (!document.hidden && !lendo.current) void reler();
    };
    window.addEventListener("focus", voltou);
    return () => {
      vez.current += 1;
      clearTimeout(relogio.current);
      window.removeEventListener("focus", voltou);
    };
  }, [reler]);

  // Outra pasta: o que era da anterior não aparece nem por um instante.
  const desta = estado.de === ler;
  return { dados: desta ? estado.dados : undefined, falha: desta ? estado.falha : null, reler };
}
