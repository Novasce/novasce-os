import { Botao } from "@novasce/ui";
import { useState } from "react";
import { useLeitura, usePedido } from "../leitura";
import { Moldura } from "../Moldura";
import * as ponte from "../ponte";
import { BuscaSegurada, OutraVersao } from "./Volta";

const haDias = (d: number) => (d === 0 ? "feita hoje" : d === 1 ? "feita ontem" : `feita há ${d} dias`);

export function Atualizacao({ semRede }: { semRede: boolean }) {
  const leitura = useLeitura(ponte.atualizacaoLer, 60_000);
  const pedido = usePedido("atualizacao", leitura);
  const [confirma, setConfirma] = useState(false);
  const a = leitura.dados;
  const pronta = a?.pronta ?? null;
  const jaVai = pedido.fazendo || pedido.feito ? "O computador já vai reiniciar" : undefined;
  const reiniciar = async () => {
    const falha = await pedido.fazer("reiniciar", async () => { await ponte.reiniciar(); return "Fechando tudo para reiniciar."; });
    if (falha) setConfirma(false);
  };
  return (
    <Moldura
      parte="atualizacao"
      titulo={pronta ? "Uma versão pronta" : a?.volta.situacao === "nova" ? "De volta à anterior" : "A sua versão"}
      resumo={a && a.volta.segurada !== null ? "A busca por versão nova do sistema está segurada." : "O computador busca a versão nova toda semana e só reinicia quando você manda."}
      leitura={leitura}
      pedido={pedido}
      semRede={semRede ? (pronta ? "Sem internet. A versão pronta já está na máquina e pode entrar." : "Sem internet. A busca por versão nova volta sozinha.") : null}
      esqueleto={4}
      completos={false}
    >
      {a ? (
        <div className="atualizacao">
          <section className="nova">
            {pronta ? (
              <>
                <span className="etq">{pronta.importante ? "Importante" : "Opcional"}</span>
                <span className="nome-grande">{pronta.versao}</span>
                <p className="muda">{pronta.muda}</p>
                <p className="custo">{confirma ? "Salve o que está aberto. Reiniciar agora?" : pronta.custo}</p>
                <div className="botoes">
                  {confirma ? (
                    // O "Agora não" cai no lugar do primeiro toque: dois toques sem querer não reiniciam.
                    <>
                      <Botao autoFocus desligado={jaVai} onClick={() => setConfirma(false)}>Agora não</Botao>
                      <Botao variante="primario" desligado={jaVai} onClick={() => void reiniciar()}>Sim, reiniciar</Botao>
                    </>
                  ) : (
                    <Botao variante="primario" onClick={() => { pedido.limpar(); setConfirma(true); }}>Reiniciar agora</Botao>
                  )}
                </div>
              </>
            ) : a.volta.segurada !== null ? (
              <BuscaSegurada volta={a.volta} pedido={pedido} />
            ) : a.antiga ? (
              <p className="muda">Faz {a.dias} dias que não aparece versão nova, e a busca é toda semana. Pode ser que ela tenha parado: peça ajuda para a Novasce olhar.</p>
            ) : (
              <p className="muda">Nenhuma versão esperando. Quando houver, ela aparece aqui com o que muda.</p>
            )}
          </section>
          <dl className="versoes">
            <div className="linha"><dt>A versão de agora</dt><dd>{a.atual ?? "Sem número"}{a.dias === null ? "" : `, ${haDias(a.dias)}`}</dd></div>
            <OutraVersao volta={a.volta} pedido={pedido} />
          </dl>
        </div>
      ) : null}
    </Moldura>
  );
}
