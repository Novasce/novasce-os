import { aplicarMovimento, InternetAgora, useInternet } from "@novasce/ui";
import { useCallback, useEffect, useState } from "react";
import { BoasVindasTela } from "./BoasVindas";
import { DeVolta } from "./DeVolta";
import { Carregando, ErroCarregar } from "./Estados";
import { Fim } from "./Fim";
import { Nav } from "./Nav";
import { Passo1 } from "./Passo1";
import { Passo2 } from "./Passo2";
import { Passo3 } from "./Passo3";
import * as ponte from "./ponte";
import type { EstadoTela, Tela } from "./tipos";

export function App() {
  const [estado, setEstado] = useState<EstadoTela | null>(null);
  /** A tela à vista. Só muda quando a pessoa segue: aprovar no navegador e voltar não pula o "Feito". */
  const [tela, setTela] = useState<Tela | null>(null);
  const [falhou, setFalhou] = useState(false);
  const internet = useInternet(ponte);

  const atualizar = useCallback(async () => {
    try {
      const e = await ponte.estado();
      aplicarMovimento(e.movimento);
      setEstado(e);
      setTela((t) => t ?? e.tela);
      setFalhou(false);
      return e;
    } catch {
      setFalhou(true);
      return null;
    }
  }, []);

  const avancar = useCallback(async () => {
    const e = await atualizar();
    if (e) setTela(e.tela);
  }, [atualizar]);

  useEffect(() => {
    void atualizar();
    const f = () => void atualizar();
    window.addEventListener("focus", f);
    return () => window.removeEventListener("focus", f);
  }, [atualizar]);

  if (falhou && !estado) return <ErroCarregar tentar={() => void atualizar()} />;
  if (!estado || !tela) return <Carregando />;

  // O brain e os espaços são o mesmo passo na tela.
  const passo3 = <Passo3 estado={estado} atualizar={atualizar} aoTerminar={avancar} />;
  const conteudo = {
    "boas-vindas": <BoasVindasTela estado={estado} aoTerminar={avancar} />,
    passo1: <Passo1 estado={estado} atualizar={atualizar} aoTerminar={avancar} />,
    passo2: <Passo2 estado={estado} aoTerminar={avancar} />,
    passo3,
    espacos: passo3,
    "de-volta": <DeVolta estado={estado} atualizar={atualizar} escolherIa={() => setTela("passo2")} />,
    fim: <Fim estado={estado} atualizar={atualizar} escolherIa={() => setTela("passo2")} />,
  }[tela];

  return (
    <InternetAgora.Provider value={internet}>
      <div className="janela-comecar">
        {tela === "boas-vindas" || tela === "de-volta" ? null : <Nav estado={estado} tela={tela} />}
        <main className="conteudo">{conteudo}</main>
        <button type="button" className="botao-ajuda" aria-label="Ajuda desta tela" title="Ajuda desta tela" onClick={() => void ponte.abrirAjuda()}>?</button>
      </div>
    </InternetAgora.Provider>
  );
}
