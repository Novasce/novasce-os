import type { HTMLAttributes } from "react";
import "./titulo.css";

export type TituloProps = Omit<HTMLAttributes<HTMLElement>, "children"> & {
  children: string;
  /** A palavra que importa, em Instrument Serif itálico. Sem ela, vale a última do título. */
  palavra?: string;
  como?: "h1" | "h2" | "label";
  htmlFor?: string;
  tamanho?: "grande" | "medio" | "pequeno";
};

const LETRA = /[\p{L}\p{N}]/u;

/** Parte o título em antes, palavra e depois. A pontuação do fim fica fora do itálico. */
export function partirTitulo(texto: string, palavra?: string): [string, string, string] {
  if (palavra) {
    const i = texto.lastIndexOf(palavra);
    if (i >= 0) return [texto.slice(0, i), palavra, texto.slice(i + palavra.length)];
  }
  let fim = texto.length;
  while (fim > 0 && !LETRA.test(texto[fim - 1])) fim -= 1;
  const inicio = texto.lastIndexOf(" ", fim - 1) + 1;
  return [texto.slice(0, inicio), texto.slice(inicio, fim), texto.slice(fim)];
}

/** Título da casa: letra regular, com uma palavra em Instrument Serif itálico. */
export function Titulo({ children, palavra, como: Marca = "h1", tamanho = "medio", className, ...resto }: TituloProps) {
  const [antes, destaque, depois] = partirTitulo(children, palavra);
  return (
    <Marca className={["nv-titulo", `nv-titulo--${tamanho}`, className].filter(Boolean).join(" ")} {...resto}>
      {antes}
      {destaque ? <em>{destaque}</em> : null}
      {depois}
    </Marca>
  );
}
