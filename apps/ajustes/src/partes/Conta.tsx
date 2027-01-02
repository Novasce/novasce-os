import { useState } from "react";
import { useLeitura, usePedido } from "../leitura";
import { Moldura } from "../Moldura";
import * as ponte from "../ponte";
import { PERGUNTA_IA } from "../textos";

export function Conta({ semRede }: { semRede: boolean }) {
  const leitura = useLeitura(ponte.contaLer, 60_000);
  const pedido = usePedido("conta", leitura);
  const [marcado, setMarcado] = useState<boolean | null>(null);
  const [ia, setIa] = useState<boolean | null>(null);
  const c = leitura.dados;
  const meuDia = async (ligado: boolean) => {
    setMarcado(ligado);
    await pedido.fazer("meu-dia", async () => {
      await ponte.contaMeuDia(ligado);
      return ligado ? "O Meu dia abre na próxima vez que você chegar." : "O Meu dia não abre mais sozinho.";
    });
    setMarcado(null);
  };
  const perguntaIa = async (ligado: boolean) => {
    setIa(ligado);
    await pedido.fazer("pergunta-ia", async () => {
      await ponte.contaPerguntaIa(ligado);
      return ligado ? "Ligado. A linha aparece na próxima vez que você abrir a busca." : "Desligado. A busca não oferece mais a IA.";
    });
    setIa(null);
  };
  return (
    <Moldura parte="conta" titulo="A sua conta" resumo="Quem está usando o computador agora." leitura={leitura} pedido={pedido} semRede={semRede && c && !c.daSala ? "Sem internet. O Meu dia espera ela voltar." : null} esqueleto={3}>
      {c ? (
        <div className="conta">
          <div className="quem">
            <span className="nome-grande">{c.nome}</span>
            {c.nome === c.usuario ? null : <span className="nota-linha">Entra como {c.usuario}</span>}
          </div>
          <p className="papel">
            {c.daSala
              ? "Esta é a conta da Sala, que não é de ninguém. Para mudar os seus ajustes, entre na sua."
              : c.administra
                ? "Você administra esta máquina: pode mudar o sistema e cuidar das contas."
                : "Você usa tudo o que está aqui. Mudar o sistema fica com quem administra a máquina."}
          </p>
          <label className="opcao larga">
            <input type="checkbox" checked={!c.daSala && (marcado ?? c.meuDia)} disabled={c.daSala} onChange={(e) => void meuDia(e.target.checked)} />
            <span className="nome">Abrir o Meu dia ao chegar</span>
            <span className="nota-linha">{c.daSala ? "Só na conta de uma pessoa" : "Uma vez por dia, na primeira entrada"}</span>
          </label>
          {c.perguntaIa === null ? null : (
            <div className="com-ia">
              <label className="opcao larga">
                <input type="checkbox" aria-describedby="sobre-a-ia" checked={ia ?? c.perguntaIa} onChange={(e) => void perguntaIa(e.target.checked)} />
                <span className="nome">Perguntar à IA pela busca</span>
                <span className="nota-linha">Só na sua conta</span>
              </label>
              <div id="sobre-a-ia" className="sobre-a-ia">{PERGUNTA_IA.map((t) => <p key={t}>{t}</p>)}</div>
            </div>
          )}
        </div>
      ) : null}
    </Moldura>
  );
}
