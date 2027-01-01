import { aplicarMovimento, Botao, InternetAgora, Titulo, useInternet } from "@novasce/ui";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { Central } from "./Central";
import * as ponte from "./ponte";
import type { TelaInicial } from "./tipos";

export function App() {
  const [inicial, setInicial] = useState<TelaInicial | null>(null);
  const [falhou, setFalhou] = useState(false);
  const internet = useInternet(ponte);
  const abrir = () => {
    setFalhou(false);
    void ponte.telaInicial().then(setInicial, () => setFalhou(true));
  };
  useEffect(() => {
    void ponte.movimento().then(aplicarMovimento, () => undefined);
    abrir();
    if (import.meta.env.VITE_PONTE === "falsa") return;
    const p = listen<TelaInicial>("ajuda://tela", (e) => setInicial(e.payload));
    return () => void p.then((f) => f());
  }, []);
  if (falhou)
    return (
      <section className="nao-abriu">
        <Titulo palavra="abriu">A Ajuda não abriu. Nada do que você fez se perdeu.</Titulo>
        <p className="resumo">Tente de novo. Se continuar, feche esta janela e chame a Ajuda outra vez pela barra.</p>
        <Botao variante="primario" onClick={abrir}>Tentar de novo</Botao>
      </section>
    );
  if (!inicial) return <div className="esqueleto" style={{ height: "100vh" }} role="status" aria-label="Carregando a Ajuda" aria-busy="true" />;
  return <InternetAgora.Provider value={internet}><Central inicial={inicial} /></InternetAgora.Provider>;
}
