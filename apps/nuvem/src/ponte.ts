import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import * as falsa from "./ponte-falsa";
import type { Escolha, Nota, Pasta, Qual, Vista } from "./tipos";

const f = import.meta.env.VITE_PONTE === "falsa";
const i = <T>(c: string, a?: Record<string, unknown>) => invoke<T>(c, a);

/** A nota em que a janela abre, quando foi o sinal da barra que a chamou. */
export const perguntaInicial = (): Promise<string | null> => (f ? falsa.perguntaInicial() : i("pergunta_inicial"));
/** O sinal foi tocado com a janela já aberta. Devolve quem para de ouvir. */
export const aoPedirPergunta = (abrir: () => void): (() => void) => {
  if (f) return () => undefined;
  const p = listen("nuvem://pergunta", abrir);
  return () => void p.then((parar) => parar());
};
export const movimento = (): Promise<number> => (f ? falsa.movimento() : i("movimento"));

export const pastaLer = (qual: Qual): Promise<Pasta> => (f ? falsa.pastaLer(qual) : i("pasta_ler", { qual }));
export const notaLer = (nota: string): Promise<Nota | null> => (f ? falsa.notaLer(nota) : i("nota_ler", { nota }));
export const notaEscolher = (nota: string, vistas: Vista[], escolha: Escolha): Promise<void> => (f ? falsa.notaEscolher(nota, vistas, escolha) : i("nota_escolher", { nota, vistas, escolha }));

export const abrir = (qual: Qual, caminhos: string[]): Promise<void> => (f ? falsa.nada() : i("abrir", { qual, caminhos }));
export const abrirComecar = (): Promise<void> => (f ? falsa.nada() : i("abrir_comecar"));
