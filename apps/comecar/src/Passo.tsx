import { fichaPorId } from "@novasce/ajuda";
import { Ficha, Titulo } from "@novasce/ui";
import type { ReactNode } from "react";

export type Tom = "" | "alerta" | "ok" | "erro";

/** Linha de estado com altura reservada: trocar o texto não mexe na tela. O ponto pulsa enquanto algo anda. */
export function Estado({ tom = "", andando = false, children }: { tom?: Tom; andando?: boolean; children?: ReactNode }) {
  return (
    <div className={`status passo-status ${tom}`} role="status">
      {andando ? <span className="ponto pulsa" aria-hidden="true" /> : null}
      <span>{children}</span>
    </div>
  );
}

export function FichaAoLado({ id }: { id: string }) {
  const f = fichaPorId(id)!;
  return (
    <aside className="lado" aria-label={`Ficha: ${f.nome}`}>
      <Ficha key={id} oQueE={f.oQueE} paraQueServe={f.paraQueServe} comoFunciona={f.comoFunciona} quantoCusta={f.quantoCusta} precisaInstalar={f.precisaInstalar} comando={f.comando} />
    </aside>
  );
}

export type PassoProps = {
  etiqueta?: string;
  titulo: string;
  palavra: string;
  /** Para que serve, dito antes de pedir qualquer coisa. */
  para: string;
  lado: ReactNode;
  estado?: ReactNode;
  acoes: ReactNode;
  children: ReactNode;
};

/** A mesma moldura nos três passos e no fim: título, corpo, estado e botões ficam sempre no mesmo lugar. */
export function Passo({ etiqueta, titulo, palavra, para, lado, estado, acoes, children }: PassoProps) {
  return (
    <div className="passo">
      <section className="passo-corpo">
        {etiqueta ? <span className="etq"><span className="etq teal">{etiqueta}.</span> Pode fechar: o Começar volta neste ponto.</span> : null}
        <Titulo className="titulo-passo" palavra={palavra}>{titulo}</Titulo>
        <p className="para">{para}</p>
        <div className="passo-meio">{children}</div>
        {estado}
        <div className="acoes">{acoes}</div>
      </section>
      {lado}
    </div>
  );
}
