import { useCallback, useEffect, useRef, useState } from "react";
import * as ponte from "./ponte";
import type { Falha, Parte } from "./tipos";

/** O que funciona, sem nada de aparência: ler de tempos em tempos e fazer um pedido por vez. */

export function comoFalha(e: unknown): Falha {
  if (e && typeof e === "object" && "mensagem" in e) return e as Falha;
  return { tipo: "nao-deu", mensagem: "Não deu certo. Nada mudou." };
}

export type Leitura<T> = {
  /** O último que veio. Fica na tela mesmo se a leitura seguinte falhar. */
  dados: T | null;
  falha: Falha | null;
  /** Quando os dados vieram. */
  em: number | null;
  reler: () => Promise<void>;
  /** Durante um pedido a tela não lê: no meio de uma troca de rede não há o que mostrar. */
  segurar: (sim: boolean) => void;
};

const FALSA = import.meta.env.VITE_PONTE === "falsa";

/** Lê ao abrir, ao voltar para a janela e a cada `cada` ms. Escondida, a janela não lê nada. */
export function useLeitura<T>(ler: () => Promise<T>, cada: number): Leitura<T> {
  const [estado, setEstado] = useState<Omit<Leitura<T>, "reler" | "segurar">>({ dados: null, falha: null, em: null });
  const vez = useRef(0);
  const lendo = useRef(false);
  const segura = useRef(false);
  const segurar = useCallback((sim: boolean) => {
    segura.current = sim;
    // A leitura que já tinha saído também não conta.
    if (sim) vez.current += 1;
  }, []);

  // Só a leitura mais nova conta: uma antiga que demorou não desfaz na tela o que acabou de mudar.
  const reler = useCallback(async () => {
    const minha = (vez.current += 1);
    lendo.current = true;
    try {
      const dados = await ler();
      if (minha === vez.current) setEstado({ dados, falha: null, em: Date.now() });
    } catch (e) {
      if (minha === vez.current) setEstado((a) => ({ ...a, falha: comoFalha(e) }));
    } finally {
      lendo.current = false;
    }
  }, [ler]);

  useEffect(() => {
    void reler();
    return () => void (vez.current += 1);
  }, [reler]);

  useEffect(() => {
    const deTempoEmTempo = () => {
      if (!document.hidden && !lendo.current && !segura.current) void reler();
    };
    const relogio = setInterval(deTempoEmTempo, FALSA ? Math.min(cada, 400) : cada);
    window.addEventListener("focus", deTempoEmTempo);
    document.addEventListener("visibilitychange", deTempoEmTempo);
    return () => {
      clearInterval(relogio);
      window.removeEventListener("focus", deTempoEmTempo);
      document.removeEventListener("visibilitychange", deTempoEmTempo);
    };
  }, [reler, cada]);

  return { ...estado, reler, segurar };
}

export type Pedido = {
  /** O que está sendo feito agora, pelo nome que a parte deu. */
  fazendo: string | null;
  falha: Falha | null;
  feito: string | null;
  fazer: (nome: string, acao: () => Promise<string | void>) => Promise<Falha | null>;
  limpar: () => void;
};

/**
 * Um pedido por vez. O que o sistema não deixa esta conta fazer abre o painel completo naquela
 * parte, e a frase fica na tela.
 */
export function usePedido(parte: Parte, { reler, segurar }: Pick<Leitura<unknown>, "reler" | "segurar">): Pedido {
  const [estado, setEstado] = useState<Pick<Pedido, "fazendo" | "falha" | "feito">>({ fazendo: null, falha: null, feito: null });
  const ocupado = useRef(false);
  const fazer = useCallback<Pedido["fazer"]>(
    async (nome, acao) => {
      if (ocupado.current) return null;
      ocupado.current = true;
      segurar(true);
      setEstado({ fazendo: nome, falha: null, feito: null });
      let falha: Falha | null = null;
      let feito: string | null = null;
      try {
        feito = (await acao()) ?? null;
      } catch (e) {
        falha = comoFalha(e);
        if (falha.tipo === "sem-permissao") void ponte.abrirCompletos(parte).catch(() => undefined);
      }
      segurar(false);
      await reler();
      ocupado.current = false;
      setEstado({ fazendo: null, falha, feito });
      return falha;
    },
    [parte, reler, segurar],
  );
  const limpar = useCallback(() => setEstado((a) => ({ ...a, falha: null, feito: null })), []);
  return { ...estado, fazer, limpar };
}

/** Manda só o último valor: arrastar o volume não faz fila. */
export function useUltimo(mandar: (v: number) => Promise<void>): (v: number) => void {
  const espera = useRef<number | null>(null);
  const indo = useRef(false);
  return useCallback(
    (v) => {
      espera.current = v;
      if (indo.current) return;
      indo.current = true;
      void (async () => {
        while (espera.current !== null) {
          const agora = espera.current;
          espera.current = null;
          await mandar(agora);
        }
        indo.current = false;
      })();
    },
    [mandar],
  );
}

/**
 * A lista na ordem em que a pessoa já a viu: quem chega entra no fim, para nenhuma linha trocar de
 * lugar debaixo do ponteiro. A em uso vem sempre no alto. Com `parada`, a lista não muda.
 */
export function useListaFirme<T extends { id: string; conectada: boolean }>(itens: T[], parada: boolean): T[] {
  const vista = useRef<T[]>([]);
  if (!parada || vista.current.length === 0) {
    const antes = new Map(vista.current.map((x, n) => [x.id, n]));
    const lugar = (x: T) => (x.conectada ? -1 : (antes.get(x.id) ?? Infinity));
    // A ordenação do JavaScript mantém a ordem de quem empata: os novos seguem a do sistema.
    vista.current = [...itens].sort((a, b) => (lugar(a) === lugar(b) ? 0 : lugar(a) - lugar(b)));
  }
  return vista.current;
}
