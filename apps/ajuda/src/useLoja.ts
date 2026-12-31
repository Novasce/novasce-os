import { useCallback, useEffect, useState } from "react";
import * as ponte from "./ponte";
import type { AplicativoDaLoja, Loja } from "./tipos";

/** De quanto em quanto tempo perguntar de novo, em ms. */
const INSTALANDO = 2000;
const SEM_REDE = 5000;

/** O que aconteceu com o toque da pessoa nesta tela. O resto quem conta é a máquina. */
export type Toque = "pediu" | "nao-pediu" | "abrindo" | "nao-abriu";

/** Como está cada aplicativo. Quem sabe é a máquina: a tela pergunta de novo enquanto algo instala ou falta rede. */
export function useLoja() {
  const [loja, setLoja] = useState<Loja | null>(null);
  const [toques, setToques] = useState<Record<string, Toque>>({});
  const ler = useCallback(() => ponte.loja().then(setLoja), []);
  useEffect(() => {
    void ler();
    window.addEventListener("focus", ler);
    return () => window.removeEventListener("focus", ler);
  }, [ler]);
  useEffect(() => {
    const instalando = loja?.aplicativos.some((a) => a.estado === "instalando");
    if (!loja || (loja.rede && !instalando)) return;
    const t = setTimeout(() => void ler(), instalando ? INSTALANDO : SEM_REDE);
    return () => clearTimeout(t);
  }, [loja, ler]);

  const anotar = (id: string, t: Toque) => setToques((a) => ({ ...a, [id]: t }));
  const instalar = async (id: string) => {
    anotar(id, "pediu");
    await ponte.lojaInstalar(id).catch(() => anotar(id, "nao-pediu"));
    await ler();
  };
  const abrir = async (id: string) => {
    await ponte.lojaAbrir(id).then(() => anotar(id, "abrindo"), () => anotar(id, "nao-abriu"));
    await ler();
  };
  const como = (id: string): AplicativoDaLoja | undefined => loja?.aplicativos.find((a) => a.id === id);
  return { rede: loja?.rede ?? true, como, toques, instalar, abrir };
}

export type UsoDaLoja = ReturnType<typeof useLoja>;
