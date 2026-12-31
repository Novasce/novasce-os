import { InternetAgora, semRede, useNaVolta } from "@novasce/ui";
import { useCallback, useContext, useEffect, useRef, useState } from "react";
import type { Codigo, ErroVisao, Espera } from "./tipos";

export type FaseCodigo =
  | { fase: "parado" }
  | { fase: "pedindo" }
  | { fase: "esperando"; codigo: Codigo; semRede: boolean }
  | { fase: "pronto" }
  /** Com `codigo`, ele ainda vale: tentar de novo continua dele. Sem, é preciso pedir outro. */
  | { fase: "erro"; erro: ErroVisao; codigo?: Codigo };

/**
 * Pede o código, espera a aprovação no intervalo pedido e avisa quando termina. Rede que cai durante a
 * espera não joga o código fora: a tela diz que está sem internet e continua sozinha na volta. Sem rede
 * nenhuma ela não tenta; com rede ligada e sem resposta, segue no mesmo ritmo.
 */
export function usarCodigo(iniciar: () => Promise<Codigo>, esperar: () => Promise<Espera>, aoTerminar: () => void, automatico = true) {
  const [f, setF] = useState<FaseCodigo>({ fase: automatico ? "pedindo" : "parado" });
  // As funções mudam a cada desenho da tela; a espera em curso não pode recomeçar por isso.
  const funcoes = useRef({ iniciar, esperar, aoTerminar });
  funcoes.current = { iniciar, esperar, aoTerminar };
  const vez = useRef(0);
  const parada = semRede(useContext(InternetAgora));
  const falta = useRef(false);
  const voltou = useRef<() => void>(() => undefined);
  useEffect(() => {
    falta.current = parada;
    if (!parada) voltou.current();
  }, [parada]);

  const acompanhar = useCallback(async (codigo: Codigo) => {
    const minha = ++vez.current;
    let intervalo = codigo.intervalo * 1000;
    setF({ fase: "esperando", codigo, semRede: false });
    for (;;) {
      await new Promise((r) => window.setTimeout(r, intervalo));
      if (falta.current) {
        setF((a) => (a.fase === "esperando" && vez.current === minha ? { ...a, semRede: true } : a));
        await new Promise<void>((r) => { voltou.current = r; });
      }
      if (vez.current !== minha) return;
      try {
        const r = await funcoes.current.esperar();
        if (vez.current !== minha) return;
        if (r === "pronto") {
          setF({ fase: "pronto" });
          funcoes.current.aoTerminar();
          return;
        }
        if (r === "devagar") intervalo += 5000;
        setF((a) => (a.fase === "esperando" && a.semRede ? { ...a, semRede: false } : a));
      } catch (e) {
        if (vez.current !== minha) return;
        const erro = e as ErroVisao;
        if (erro.tipo !== "sem-internet") {
          setF({ fase: "erro", erro, codigo: erro.tipo === "recusado" ? undefined : codigo });
          return;
        }
        setF({ fase: "esperando", codigo, semRede: true });
      }
    }
  }, []);

  const pedir = useCallback(async () => {
    const minha = ++vez.current;
    setF({ fase: "pedindo" });
    try {
      const codigo = await funcoes.current.iniciar();
      if (vez.current === minha) void acompanhar(codigo);
    } catch (e) {
      if (vez.current === minha) setF({ fase: "erro", erro: e as ErroVisao });
    }
  }, [acompanhar]);

  const tentar = () => void (f.fase === "erro" && f.codigo ? acompanhar(f.codigo) : pedir());
  useNaVolta(f.fase === "erro" && f.erro.tipo === "sem-internet", tentar);

  useEffect(() => {
    if (automatico) void pedir();
    return () => {
      vez.current += 1;
    };
  }, [automatico, pedir]);

  return { f, pedir, tentar };
}
