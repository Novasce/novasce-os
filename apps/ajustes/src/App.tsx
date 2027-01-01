import { aplicarMovimento, Catavento, Frequencia } from "@novasce/ui";
import { useEffect, useState } from "react";
import { useLeitura } from "./leitura";
import { Atualizacao } from "./partes/Atualizacao";
import { Completos } from "./partes/Completos";
import { Conta } from "./partes/Conta";
import { Letra } from "./partes/Letra";
import { Maquina } from "./partes/Maquina";
import { Rede } from "./partes/Rede";
import { Som } from "./partes/Som";
import * as ponte from "./ponte";
import { NOME_DA_PARTE, semInternet } from "./textos";
import { PARTES, type Parte } from "./tipos";

export function App() {
  const [pedida, setParte] = useState<Parte | null>(null);
  const [sozinha, setSozinha] = useState(false);
  // "A conta da máquina" só existe na que trabalha sozinha.
  const parte = pedida === "maquina" && !sozinha ? "rede" : pedida;
  useEffect(() => {
    void ponte.movimento().then(aplicarMovimento).catch(() => undefined);
    // As duas juntas: a lista das partes não muda depois que a janela aparece.
    void Promise.all([ponte.parteInicial().catch(() => "rede" as const), ponte.trabalhaSozinha().catch(() => false)]).then(([p, s]) => {
      setSozinha(s);
      setParte(p);
    });
    return ponte.aoPedirParte(setParte);
  }, []);

  // A rede é lida aqui em cima: cada parte precisa saber se há internet.
  const rede = useLeitura(ponte.redeLer, parte === "rede" ? 4000 : 15_000);
  const sem = semInternet(rede.dados);
  // Quem ouve o sistema é o serviço da casa: a tela lê de novo na hora em que ele avisa.
  const { reler } = rede;
  useEffect(() => ponte.aoMudarInternet(() => void reler()), [reler]);

  return (
    <div className="janela">
      <nav className="partes" aria-label="Partes dos Ajustes">
        <span className="casa"><Catavento tamanho={22} cor="var(--teal)" />Ajustes</span>
        {PARTES.filter((p) => p !== "maquina" || sozinha).map((p) => (
          <button key={p} type="button" aria-current={parte === p ? "page" : undefined} onClick={() => setParte(p)}>{NOME_DA_PARTE[p]}</button>
        ))}
        <Frequencia className="onda" acorda={parte ?? ""} />
      </nav>
      {parte === "rede" ? <Rede leitura={rede} /> : null}
      {parte === "som" ? <Som semRede={sem} /> : null}
      {parte === "letra" ? <Letra semRede={sem} /> : null}
      {parte === "conta" ? <Conta semRede={sem} /> : null}
      {parte === "maquina" ? <Maquina semRede={sem} /> : null}
      {parte === "atualizacao" ? <Atualizacao semRede={sem} /> : null}
      {parte === "completos" ? <Completos semRede={sem} /> : null}
    </div>
  );
}
