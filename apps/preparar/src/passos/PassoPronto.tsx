import { useCallback, useEffect, useRef, useState } from "react";
import { Botao, Titulo } from "@novasce/ui";
import { api, frase } from "../api";
import type { Papel } from "../estado";

/** O que acontece ao reiniciar, em cada papel. */
export function aoReiniciar(papel: Papel, nome: string): string[] {
  switch (papel) {
    case "notebook":
      return ["Ao reiniciar, ela para na tela de entrar.", "A pessoa entra com a conta e a senha dela."];
    case "sede":
      return ["Ao reiniciar, ela liga direto na Sala, em tela cheia, sem ninguém entrar.", "Se ela pedir a senha do disco, digite."];
    case "autonoma":
      return [
        "Ao reiniciar, ela fica ligada sozinha, sem ninguém entrar.",
        "Reinicie com o monitor e o teclado ligados. Se ela pedir a senha do disco, digite.",
        "Quando a tela de entrar aparecer, o monitor pode sair.",
        `No Tenancy, em Máquinas, ela aparece como ${nome}. Se ela sumir de lá, veja a tomada e a rede.`,
        "Se não for isso, ligue o monitor de novo: ela pode estar parada na senha do disco.",
      ];
  }
}

export function PassoPronto({ papel, registrado, nome, aviso }: { papel: Papel; registrado: boolean; nome: string; aviso: string | null }) {
  const [erro, setErro] = useState("");
  const [marcada, setMarcada] = useState(false);
  const marcou = useRef(false);

  // Sem esta marca, o Preparar abriria de novo no próximo login: só reinicia depois dela.
  const marcar = useCallback(() => {
    setErro("");
    api
      .concluir()
      .then(() => setMarcada(true))
      .catch((e) => setErro(frase(e)));
  }, []);

  useEffect(() => {
    if (marcou.current) return;
    marcou.current = true;
    marcar();
  }, [marcar]);

  return (
    <section className="passo">
      <Titulo tamanho="grande">Tudo pronto</Titulo>
      <ul className="linhas">
        {aoReiniciar(papel, nome).map((linha) => (
          <li key={linha}>{linha}</li>
        ))}
      </ul>
      {aviso && (
        <p className="linha-estado linha-estado--alerta">
          <span className="ponto" aria-hidden="true" />
          {aviso}
        </p>
      )}
      {!registrado && (
        <p className="texto texto--apagado">
          O registro no Tenancy ficou para depois. Quando o módulo estiver no ar, registre pelo terminal com sudo
          novasce-sinal pair.
        </p>
      )}
      <p className="aviso-erro" role="alert">{erro}</p>
      <div className="acoes">
        {erro && !marcada ? (
          <Botao variante="primario" onClick={marcar}>Tentar de novo</Botao>
        ) : (
          <Botao variante="primario" disabled={!marcada} onClick={() => api.reiniciar().catch((e) => setErro(frase(e)))}>
            Reiniciar agora
          </Botao>
        )}
        <Botao onClick={() => void api.fechar()}>Depois</Botao>
      </div>
    </section>
  );
}
