import { useCallback, useState } from "react";
import { comoFalha, useLeitura, usePedido, useUltimo } from "../leitura";
import { Moldura } from "../Moldura";
import * as ponte from "../ponte";
import type { Aparelho } from "../tipos";

export function Som({ semRede }: { semRede: boolean }) {
  const leitura = useLeitura(ponte.somLer, 4000);
  const pedido = usePedido("som", leitura);
  const { fazer } = pedido;
  const s = leitura.dados;
  /** O que a mão está arrastando vale na tela até o sistema confirmar. */
  const [arrastando, setArrastando] = useState<number | null>(null);
  const [escolhido, setEscolhido] = useState<string | null>(null);

  const mandar = useUltimo(
    useCallback(
      async (v: number) => {
        // Fora da fila dos outros pedidos: nenhum valor de volume se perde esperando a vez.
        const falha = await ponte.somVolume(v).then(() => null, comoFalha);
        await fazer("volume", async () => { if (falha) throw falha; });
        setArrastando((a) => (a === v ? null : a));
      },
      [fazer],
    ),
  );
  const trocar = async (microfone: boolean, id: string) => {
    setEscolhido(id);
    await fazer(id, () => ponte.somTrocar(microfone, id));
    setEscolhido(null);
  };
  const volume = Math.min(100, arrastando ?? s?.volume ?? 0);
  const temSaida = (s?.saidas.length ?? 0) > 0;

  return (
    <Moldura parte="som" titulo="O som" resumo="O volume, por onde o som sai e por onde a sua voz entra." leitura={leitura} pedido={pedido} semRede={semRede ? "Sem internet. O som e falar em vez de digitar continuam funcionando." : null} esqueleto={5}>
      {s ? (
        <div className="som">
          <div className="volume">
            <label htmlFor="volume">Volume</label>
            <input id="volume" type="range" min={0} max={100} step={1} value={volume} disabled={!temSaida} onChange={(e) => { const v = Number(e.target.value); setArrastando(v); mandar(v); }} />
            <output htmlFor="volume">{volume}%</output>
            <label className="marca"><input type="checkbox" checked={s.mudo} disabled={!temSaida} onChange={(e) => { const mudo = e.target.checked; void fazer("mudo", () => ponte.somCalar(false, mudo)); }} />Sem som</label>
          </div>
          <div className="duas">
            <Lista titulo="Por onde o som sai" nome="saida" itens={s.saidas} vazio="Nenhuma saída de som. Ligue uma caixa ou um fone, e ele aparece aqui." escolhido={escolhido} trocar={(id) => void trocar(false, id)} />
            <Lista titulo="Microfone" nome="microfone" itens={s.microfones} vazio="Nenhum microfone. Ligue um fone com microfone, e ele aparece aqui." escolhido={escolhido} trocar={(id) => void trocar(true, id)}>
              <label className="marca"><input type="checkbox" checked={s.microfoneMudo} disabled={s.microfones.length === 0} onChange={(e) => { const mudo = e.target.checked; void fazer("mudo", () => ponte.somCalar(true, mudo)); }} />Desligado</label>
            </Lista>
          </div>
          {s.falaEmQualquerCampo ? (
            <p className="atalho">
              <span>Falar em vez de digitar: {s.atalho ? <>segure <b>{s.atalho}</b> e fale.</> : "está sem atalho."}</span>
              <button type="button" className="link" onClick={() => void ponte.abrirAtalhos().catch(() => undefined)}>{s.atalho ? "Trocar o atalho" : "Escolher um atalho"}</button>
            </p>
          ) : null}
        </div>
      ) : null}
    </Moldura>
  );
}

type ListaProps = { titulo: string; nome: string; itens: Aparelho[]; vazio: string; escolhido: string | null; trocar: (id: string) => void; children?: React.ReactNode };

function Lista({ titulo, nome, itens, vazio, escolhido, trocar, children }: ListaProps) {
  const marcado = itens.some((a) => a.id === escolhido) ? escolhido : itens.find((a) => a.emUso)?.id;
  return (
    <fieldset>
      <div className="cabeca"><legend className="etq">{titulo}</legend>{children}</div>
      {itens.length === 0 ? <p className="nada">{vazio}</p> : null}
      {itens.map((a) => (
        <label key={a.id} className="opcao">
          <input type="radio" name={nome} checked={marcado === a.id} onChange={() => trocar(a.id)} />
          <span className="nome" title={a.nome}>{a.nome}</span>
          {a.ligado ? null : <span className="nota-linha">Nada ligado</span>}
        </label>
      ))}
    </fieldset>
  );
}
