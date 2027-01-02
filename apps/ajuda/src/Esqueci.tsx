import { Botao, Titulo, useNaVolta } from "@novasce/ui";
import { useCallback, useEffect, useState } from "react";
import * as ponte from "./ponte";
import type { Esqueci as Dados } from "./tipos";

/** As três coisas que a pessoa quer saber, com código ou sem: nada se perde, e ninguém troca a senha à distância. */
const TRES = [
  ["Cortado", "Nada. A sua conta no Tenancy e os outros aparelhos continuam."],
  ["Falta", "Alguém da casa conferir que é você e trocar a senha, com a máquina na mão. A resposta chega no sino do Tenancy."],
  ["Continua aqui", "Os seus arquivos. Depois da troca, o Wi-Fi e os aplicativos podem pedir a senha deles de novo."],
] as const;

export function Esqueci({ voltar }: { voltar: () => void }) {
  const [d, setD] = useState<Dados | null>(null);
  const [erro, setErro] = useState("");
  const buscar = useCallback(() => {
    void ponte.esqueci().then((x) => { setD(x); setErro(""); }, (e) => setErro(String(e)));
  }, []);
  useEffect(buscar, [buscar]);
  useNaVolta(erro.startsWith("Sem internet"), buscar);
  return (
    <section className="esqueci">
      <div className="qr" aria-label="Código para o celular" dangerouslySetInnerHTML={{ __html: d?.svg ?? "" }} />
      <div className="esqueci-texto">
        <Titulo como="h2">{d?.titulo ?? (erro ? "Não deu para gerar o código" : "Esqueceu a senha?")}</Titulo>
        <p className="resumo">{erro || d?.linha || ""}</p>
        <dl className="tres">
          {TRES.map(([nome, texto]) => <div key={nome}><dt>{nome}</dt><dd>{texto}</dd></div>)}
        </dl>
        <p className="sem-celular">Sem celular, fale com quem cuida das máquinas.</p>
        <div style={{ marginTop: "auto" }}><Botao onClick={voltar}>Voltar</Botao></div>
      </div>
    </section>
  );
}
