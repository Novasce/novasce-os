import { Botao } from "@novasce/ui";
import { useState } from "react";
import { useLeitura, usePedido } from "../leitura";
import { Aviso, Moldura } from "../Moldura";
import * as ponte from "../ponte";
import type { Nivel } from "../tipos";

const NIVEIS: [Nivel, string, string][] = [
  ["normal", "Normal", "Como a tela veio"],
  ["maior", "Maior", "12% a mais"],
  ["bem-maior", "Bem maior", "25% a mais"],
];

export function Letra({ semRede }: { semRede: boolean }) {
  const leitura = useLeitura(ponte.letraLer, 10_000);
  const pedido = usePedido("letra", leitura);
  const [escolhido, setEscolhido] = useState<Nivel | null>(null);
  const l = leitura.dados;
  const mudar = async (nivel: Nivel) => {
    setEscolhido(nivel);
    await pedido.fazer(nivel, async () => { await ponte.letraMudar(nivel); });
    setEscolhido(null);
  };
  return (
    <Moldura parte="letra" titulo="O tamanho da letra" palavra="letra" resumo="Vale para o sistema inteiro: letras, ícones e janelas crescem juntos." leitura={leitura} pedido={pedido} semRede={semRede ? "Sem internet. O tamanho da letra muda do mesmo jeito." : null} esqueleto={3}>
      {l && l.telas === 0 ? <Aviso texto="Nenhuma tela respondeu, e a letra está como estava. Os três tamanhos aparecem aqui quando ela responder." /> : null}
      {l && l.telas > 0 ? (
        <div className="letra">
          <div className="tamanhos" role="radiogroup" aria-label="Tamanho da letra">
            {NIVEIS.map(([nivel, nome, nota]) => (
              <label key={nivel} className={`tamanho ${nivel}`}>
                <span className="amostra" aria-hidden="true">Aa</span>
                <span className="escolha"><input type="radio" name="letra" checked={(escolhido ?? l.nivel) === nivel} onChange={() => void mudar(nivel)} />{nome}</span>
                <span className="nota-linha">{nota}</span>
              </label>
            ))}
          </div>
          <div className="atrasada">
            {l.atrasadas > 0 ? (
              <>
                <p>{l.atrasadas === 1 ? "Uma tela ligada depois ainda está no tamanho dela." : `${l.atrasadas} telas ligadas depois ainda estão no tamanho delas.`}</p>
                <Botao tamanho="pequeno" onClick={() => void mudar(l.nivel)}>Acertar as telas</Botao>
              </>
            ) : null}
          </div>
        </div>
      ) : null}
    </Moldura>
  );
}
