import { Botao, Titulo } from "@novasce/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { comoFalha, useLeitura } from "./leitura";
import * as ponte from "./ponte";
import { diferenca, eMais, feito, historico, quando, todas, viram } from "./textos";
import type { Escolha, Falha, Nota } from "./tipos";

type Props = { nota: string; voltar: (frase: string) => void };

/** A nota que mudou em dois lugares. O que vem da nota é sempre texto: nada nela vira comando nem link. */
export function QualFica({ nota, voltar }: Props) {
  const ler = useCallback(() => ponte.notaLer(nota), [nota]);
  const { dados, falha: naoLeu, reler } = useLeitura(ler, 4000);
  const [indo, setIndo] = useState<string | null>(null);
  const [falha, setFalha] = useState<Falha | null>(null);
  const ocupado = useRef(false);

  // Resolvida em outro lugar enquanto a tela estava aberta.
  useEffect(() => {
    if (dados === null && !ocupado.current) voltar("Esta nota já tem uma versão só.");
  }, [dados, voltar]);

  const escolher = async (n: Nota, e: Escolha) => {
    if (ocupado.current) return;
    ocupado.current = true;
    setFalha(null);
    setIndo(e.tipo === "todas" ? "todas" : e.caminho);
    try {
      // Vai junto o que a tela mostrava: se a nota mudou desde então, nada acontece.
      await ponte.notaEscolher(n.caminho, n.versoes.map(({ caminho, hash }) => ({ caminho, hash })), e);
      voltar(feito(n, e));
    } catch (x) {
      setFalha(comoFalha(x));
      ocupado.current = false;
      setIndo(null);
      void reler();
    }
  };

  const abrir = (n: Nota) => void ponte.abrir("brain", n.versoes.map((v) => v.caminho)).catch((e) => setFalha(comoFalha(e)));
  const barra = nota.lastIndexOf("/");
  const nome = nota.slice(barra + 1).replace(/\.md$/, "") + (barra < 0 ? "" : `, em ${nota.slice(0, barra)}`);
  const espera = indo ? "Guardando a sua escolha" : undefined;
  const n = dados?.versoes.length ?? 2;
  return (
    <main className="parte pergunta" aria-busy={dados === undefined && !naoLeu}>
      <header className="topo">
        <Titulo palavra="fica">Qual fica?</Titulo>
        <p className="resumo da-nota">{nome}</p>
      </header>
      <div className="conteudo">
        {dados ? (
          <>
            <ul className="versoes" data-quantas={Math.min(n, 3)}>
              {dados.versoes.map((v) => {
                const d = diferenca(v);
                return (
                  <li key={v.caminho} className="versao">
                    <h2>{v.titulo}</h2>
                    <p className="hora">{v.quando === null ? "Sem hora conhecida" : `Mudou ${quando(v.quando)}`}</p>
                    <div className="muda">
                      <p className="etq">{d.rotulo}</p>
                      {d.linha ? <blockquote>{d.linha}</blockquote> : null}
                      <p className="etq">{d.linha ? eMais(v.mais) : ""}</p>
                    </div>
                    <Botao variante="primario" desligado={espera} aria-label={`Fica ${v.titulo.charAt(0).toLowerCase()}${v.titulo.slice(1)}`} onClick={() => void escolher(dados, { tipo: "fica", caminho: v.caminho })}>
                      {indo === v.caminho ? "Guardando" : "Fica esta"}
                    </Botao>
                  </li>
                );
              })}
            </ul>
            <div className="as-duas">
              <Botao desligado={espera} onClick={() => void escolher(dados, { tipo: "todas" })}>{indo === "todas" ? "Guardando" : todas(n)}</Botao>
              <p>{viram(n)}</p>
              <button type="button" className="link" onClick={() => abrir(dados)}>Ver em Arquivos</button>
            </div>
          </>
        ) : naoLeu ? (
          <div className="aviso">
            <p>{naoLeu.mensagem}</p>
            <Botao onClick={() => void reler()}>Tentar de novo</Botao>
          </div>
        ) : (
          <div className="versoes" data-quantas={2} role="status" aria-label="Carregando"><div className="versao esqueleto" /><div className="versao esqueleto" /></div>
        )}
      </div>
      <footer className="pe">
        <p className={`status ${falha ? "erro" : ""}`} role="status">{falha?.mensagem ?? historico(n)}</p>
        <button type="button" className="link" onClick={() => voltar("")}>Decidir depois</button>
      </footer>
    </main>
  );
}
