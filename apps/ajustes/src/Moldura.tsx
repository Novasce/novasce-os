import { Botao, Titulo } from "@novasce/ui";
import type { ReactNode } from "react";
import type { Leitura, Pedido } from "./leitura";
import * as ponte from "./ponte";
import { desatualizado } from "./textos";
import type { Parte } from "./tipos";

export type Linha = { tom?: "ok" | "alerta" | "erro"; texto: string };

/** A linha de baixo tem lugar reservado: o que ela diz muda, e nada em volta se mexe. */
export function linhaDoPe(l: Leitura<unknown>, p: Pedido | null, semRede: string | null): Linha {
  if (p?.falha) return { tom: "erro", texto: p.falha.mensagem };
  if (p?.feito) return { tom: "ok", texto: p.feito };
  if (l.dados && l.falha) return { tom: "alerta", texto: desatualizado(l.em, l.falha) };
  return { texto: semRede ?? "" };
}

export type MolduraProps = {
  parte: Parte;
  titulo: string;
  palavra?: string;
  resumo: string;
  leitura: Leitura<unknown>;
  pedido?: Pedido;
  /** O que dizer nesta parte quando não há internet. */
  semRede?: string | null;
  /** Quantas linhas o esqueleto mostra enquanto a primeira leitura não vem. */
  esqueleto: number;
  completos?: boolean;
  children: ReactNode;
};

/** A moldura de toda parte: título, conteúdo e a linha de baixo, sempre nos mesmos lugares. */
export function Moldura({ parte, titulo, palavra, resumo, leitura, pedido, semRede = null, esqueleto, completos = true, children }: MolduraProps) {
  const pe = linhaDoPe(leitura, pedido ?? null, semRede);
  const temDados = leitura.dados !== null;
  return (
    <main className="parte" aria-busy={!temDados && !leitura.falha}>
      <header className="topo">
        <Titulo palavra={palavra}>{titulo}</Titulo>
        <p className="resumo">{resumo}</p>
      </header>
      <div className="conteudo">
        {temDados ? (
          children
        ) : leitura.falha ? (
          <Aviso texto={leitura.falha.mensagem}>
            <Botao onClick={() => void leitura.reler()}>Tentar de novo</Botao>
          </Aviso>
        ) : (
          <div className="linhas" role="status" aria-label="Carregando">
            {Array.from({ length: esqueleto }, (_, n) => <div key={n} className="linha esqueleto" />)}
          </div>
        )}
      </div>
      <footer className="pe">
        <p className={`status ${pe.tom ?? ""}`} role="status">{pe.texto}</p>
        {completos ? <button type="button" className="link" onClick={() => void ponte.abrirCompletos(parte).catch(() => undefined)}>Abrir os ajustes completos</button> : null}
      </footer>
    </main>
  );
}

/** Um recado no lugar do conteúdo: vazio, erro ou o que a pessoa pode fazer. */
export function Aviso({ texto, children }: { texto: string; children?: ReactNode }) {
  return (
    <div className="aviso">
      <p>{texto}</p>
      {children}
    </div>
  );
}
