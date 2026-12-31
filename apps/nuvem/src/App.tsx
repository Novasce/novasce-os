import { aplicarMovimento, Catavento, Frequencia } from "@novasce/ui";
import { useCallback, useEffect, useState } from "react";
import { Lista } from "./Lista";
import * as ponte from "./ponte";
import { QualFica } from "./QualFica";
import { NOME } from "./textos";
import { PASTAS, type Qual } from "./tipos";

export function App() {
  const [qual, setQual] = useState<Qual>("brain");
  /** A nota em pergunta; `undefined` enquanto não se sabe se a janela abre numa. */
  const [nota, setNota] = useState<string | null | undefined>(undefined);
  const [feito, setFeito] = useState("");

  useEffect(() => {
    void ponte.movimento().then(aplicarMovimento).catch(() => undefined);
    const perguntar = () =>
      ponte
        .perguntaInicial()
        .catch(() => null)
        .then((n) => {
          if (n) setQual("brain");
          setNota((antes) => n ?? antes ?? null);
        });
    void perguntar();
    return ponte.aoPedirPergunta(() => void perguntar());
  }, []);

  const ir = (q: Qual) => {
    setQual(q);
    setNota(null);
    setFeito("");
  };
  const abrirNota = useCallback((n: string) => {
    setFeito("");
    setNota(n);
  }, []);
  const voltar = useCallback((frase: string) => {
    setFeito(frase);
    setNota(null);
  }, []);

  return (
    <div className="janela">
      <nav className="partes" aria-label="As suas pastas">
        <span className="casa"><Catavento tamanho={22} cor="var(--teal)" />Nuvem</span>
        {PASTAS.map((p) => (
          <button key={p} type="button" aria-current={qual === p ? "page" : undefined} onClick={() => ir(p)}>{NOME[p]}</button>
        ))}
        <Frequencia className="onda" acorda={nota ?? qual} />
      </nav>
      {nota === undefined ? <main className="parte" aria-busy /> : nota ? <QualFica key={nota} nota={nota} voltar={voltar} /> : <Lista key={qual} qual={qual} feito={feito} abrirNota={abrirNota} />}
    </div>
  );
}
