import { Botao, Titulo, useNaVolta } from "@novasce/ui";
import { useCallback, useEffect, useState } from "react";
import * as ponte from "./ponte";
import type { Esqueci as Dados } from "./tipos";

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
        <p style={{ fontSize: 15, color: "var(--muted)", margin: 0 }}>Sem celular? Fale com quem administra.</p>
        <div style={{ marginTop: "auto" }}><Botao onClick={voltar}>Voltar</Botao></div>
      </div>
    </section>
  );
}
