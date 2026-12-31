import { useEffect, useRef, useState } from "react";
import { Botao, Titulo } from "@novasce/ui";
import { api } from "../api";
import type { Papel } from "../estado";

export function PassoPronto({ papel, registrado }: { papel: Papel; registrado: boolean }) {
  const [erro, setErro] = useState("");
  const marcou = useRef(false);

  useEffect(() => {
    if (marcou.current) return;
    marcou.current = true;
    api.concluir().catch((e) => setErro(String(e)));
  }, []);

  return (
    <section className="passo">
      <Titulo tamanho="grande">Máquina pronta</Titulo>
      <p className="texto">
        {papel === "sede"
          ? "Reinicie. A sede entra sozinha na conta Sede e abre a Sala em tela cheia."
          : "Reinicie para a pessoa entrar, com a senha que ela digitou."}
      </p>
      {!registrado && (
        <p className="texto texto--apagado">
          O registro no Tenancy ficou para depois. Quando o módulo estiver no ar, registre pelo terminal com sudo
          novasce-sinal pair.
        </p>
      )}
      <p className="aviso-erro" role="alert">{erro}</p>
      <div className="acoes">
        <Botao variante="primario" onClick={() => api.reiniciar().catch((e) => setErro(String(e)))}>
          Reiniciar agora
        </Botao>
        <Botao onClick={() => void api.fechar()}>Depois</Botao>
      </div>
    </section>
  );
}
