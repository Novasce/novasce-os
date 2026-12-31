import { Botao, Titulo } from "@novasce/ui";
import { memo, useCallback, useState } from "react";
import { comoFalha, useLeitura } from "./leitura";
import * as ponte from "./ponte";
import { MARCA, TITULO } from "./textos";
import type { ItemPasta, Qual } from "./tipos";

const Linha = memo(function Linha({ item, aoTocar }: { item: ItemPasta; aoTocar: (i: ItemPasta) => void }) {
  const duas = item.marca === "duas-versoes" && !item.ePasta;
  return (
    <li className={item.ePasta ? "linha" : "linha nota-da-lista"}>
      <button type="button" className="linha-dentro" onClick={() => aoTocar(item)} title={duas ? "Escolher qual fica" : "Mostrar em Arquivos"}>
        <svg className="tipo" viewBox="0 0 24 24" aria-hidden="true">
          <path d={item.ePasta ? "M3.5 6.5a1 1 0 0 1 1-1h4.7l2 2.5h8.3a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1z" : "M6.5 3.5h7.5l4 4v13h-11.5zM14 3.5v4h4"} />
        </svg>
        <span className="nome">{item.nome}{item.dentroDe ? <span className="onde"> em {item.dentroDe}</span> : null}</span>
        <span className={`marca ${item.marca}`}>{MARCA[item.marca]}</span>
      </button>
    </li>
  );
});

type Props = { qual: Qual; feito: string; abrirNota: (n: string) => void };

/** Uma das quatro pastas: cada item com o seu estado, e embaixo a frase que resume. */
export function Lista({ qual, feito, abrirNota }: Props) {
  const ler = useCallback(() => ponte.pastaLer(qual), [qual]);
  const { dados, falha, reler } = useLeitura(ler, 4000);
  const [naoAbriu, setNaoAbriu] = useState("");
  const [titulo, palavra, resumo] = TITULO[qual];

  const abrir = useCallback(
    (caminhos: string[]) => {
      setNaoAbriu("");
      void ponte.abrir(qual, caminhos).catch((e) => setNaoAbriu(comoFalha(e).mensagem));
    },
    [qual],
  );
  const aoTocar = useCallback(
    (i: ItemPasta) => {
      if (qual === "brain" && i.marca === "duas-versoes" && !i.ePasta) abrirNota(i.caminho);
      else abrir([i.caminho]);
    },
    [qual, abrirNota, abrir],
  );

  const semNada = dados && dados.itens.length === 0;
  return (
    <main className={`parte ${qual}`} aria-busy={!dados && !falha}>
      <header className="topo">
        <Titulo palavra={palavra}>{titulo}</Titulo>
        <p className="resumo">{resumo}</p>
      </header>
      <div className="conteudo">
        {dados ? (
          semNada ? (
            <div className="aviso">
              <p>{dados.existe ? "Nada por aqui ainda." : dados.frase}</p>
              {!dados.existe && (qual === "brain" || qual === "espacos") ? <Botao onClick={() => void ponte.abrirComecar().catch((e) => setNaoAbriu(comoFalha(e).mensagem))}>Abrir o Começar</Botao> : null}
            </div>
          ) : (
            <ul className="linhas">
              {dados.itens.map((i) => <Linha key={i.caminho} item={i} aoTocar={aoTocar} />)}
              {dados.foraDaLista > 0 ? <li className="linha resto">e mais {dados.foraDaLista} dentro das pastas</li> : null}
            </ul>
          )
        ) : falha ? (
          <div className="aviso">
            <p>{falha.mensagem}</p>
            <Botao onClick={() => void reler()}>Tentar de novo</Botao>
          </div>
        ) : (
          <div className="linhas" role="status" aria-label="Carregando">
            {[1, 2, 3, 4, 5].map((n) => <div key={n} className="linha esqueleto" />)}
          </div>
        )}
      </div>
      <footer className="pe">
        <p className={`status ${naoAbriu ? "erro" : feito ? "ok" : ""}`} role="status">
          {naoAbriu || feito || (falha ? "Não sei o que está salvo agora." : dados?.existe === false ? "" : dados?.frase)}
        </p>
        <button type="button" className="link" disabled={!dados?.existe} onClick={() => abrir([])}>Abrir a pasta</button>
      </footer>
    </main>
  );
}
