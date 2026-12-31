import { aplicarMovimento, Catavento, Frequencia } from "@novasce/ui";
import { useEffect, useState } from "react";
import { useLeitura } from "./leitura";
import { Atualizacao } from "./partes/Atualizacao";
import { Completos } from "./partes/Completos";
import { Conta } from "./partes/Conta";
import { Letra } from "./partes/Letra";
import { Rede } from "./partes/Rede";
import { Som } from "./partes/Som";
import * as ponte from "./ponte";
import { NOME_DA_PARTE, semInternet } from "./textos";
import { PARTES, type Parte } from "./tipos";

export function App() {
  const [parte, setParte] = useState<Parte | null>(null);
  useEffect(() => {
    void ponte.movimento().then(aplicarMovimento).catch(() => undefined);
    void ponte.parteInicial().then(setParte).catch(() => setParte("rede"));
    return ponte.aoPedirParte(setParte);
  }, []);

  // A rede é lida aqui em cima: cada parte precisa saber se há internet.
  const rede = useLeitura(ponte.redeLer, parte === "rede" ? 4000 : 15_000);
  const sem = semInternet(rede.dados);
  const [caiuEm, setCaiuEm] = useState<number | null>(null);
  const [tinha, setTinha] = useState(false);
  if (rede.dados && tinha === sem) {
    // Só marca a hora de uma queda que esta janela viu acontecer.
    setTinha(!sem);
    setCaiuEm(sem && tinha ? Date.now() : null);
  }

  return (
    <div className="janela">
      <nav className="partes" aria-label="Partes dos Ajustes">
        <span className="casa"><Catavento tamanho={22} cor="var(--teal)" />Ajustes</span>
        {PARTES.map((p) => (
          <button key={p} type="button" aria-current={parte === p ? "page" : undefined} onClick={() => setParte(p)}>{NOME_DA_PARTE[p]}</button>
        ))}
        <Frequencia className="onda" acorda={parte ?? ""} />
      </nav>
      {parte === "rede" ? <Rede leitura={rede} caiuEm={caiuEm} /> : null}
      {parte === "som" ? <Som semRede={sem} /> : null}
      {parte === "letra" ? <Letra semRede={sem} /> : null}
      {parte === "conta" ? <Conta semRede={sem} /> : null}
      {parte === "atualizacao" ? <Atualizacao semRede={sem} /> : null}
      {parte === "completos" ? <Completos semRede={sem} /> : null}
    </div>
  );
}
