import { RECOMENDADOS } from "@novasce/ajuda";
import { Botao, Titulo } from "@novasce/ui";
import { useState } from "react";
import { Aplicativo } from "./Aplicativo";
import * as ponte from "./ponte";
import { useLoja } from "./useLoja";

export function Loja({ voltar, abrirFicha }: { voltar: () => void; abrirFicha: (id: string) => void }) {
  const uso = useLoja();
  const [semCompleta, setSemCompleta] = useState(false);
  return (
    <section className="detalhe">
      <Botao tamanho="pequeno" onClick={voltar}>Voltar</Botao>
      <Titulo como="h2">Escolhidos pela casa</Titulo>
      <p className="resumo">Entram só na sua conta. Não pedem senha de administrador.</p>
      <ul className="aplicativos">
        {RECOMENDADOS.map((r) => (
          <Aplicativo key={r.id} app={r} uso={uso} nome={<button type="button" className="link nome" title="O que é e quanto custa" onClick={() => abrirFicha(r.ficha)}>{r.nome}</button>} />
        ))}
      </ul>
      <div className="pe-da-loja">
        <Botao tamanho="pequeno" onClick={() => void ponte.lojaCompleta().then(() => setSemCompleta(false), () => setSemCompleta(true))}>Ver todos os aplicativos</Botao>
        <span role="status" className="frase erro">{semCompleta ? "A loja completa não abriu neste computador. Peça ajuda dizendo o nome do aplicativo." : ""}</span>
      </div>
    </section>
  );
}
