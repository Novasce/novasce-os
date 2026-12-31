import { Botao, InternetAgora, Titulo } from "@novasce/ui";
import { useContext, useState } from "react";
import * as ponte from "./ponte";
import type { PreparoPedido } from "./tipos";
import type { PedidoEmCurso } from "./usePedido";

/** O que vai junto, em uma linha. Tem que dizer tudo o que sai: ver `dados_maquina.rs`. */
export function vaiJunto(p: PreparoPedido): string {
  const partes = [
    p.maquina ? `o nome desta máquina (${p.maquina})` : "",
    p.versao ? `a versão (${p.versao})` : "",
    // Vem vazia quando a sessão não diz o nome: a conta vai do mesmo jeito, e a linha avisa.
    p.conta === null ? "" : p.conta ? `a conta em uso (${p.conta})` : "a conta em uso",
  ].filter(Boolean);
  if (partes.length === 0) return "Vai junto: nada além do que está aqui.";
  const lista = partes.length === 1 ? partes[0] : `${partes.slice(0, -1).join(", ")} e ${partes[partes.length - 1]}`;
  return `Vai junto: ${lista}. Nada além disso.`;
}

function Recibo({ pedido, verPedidos }: { pedido: PedidoEmCurso; verPedidos: () => void }) {
  const chegou = pedido.fase === "chegou";
  // Só fala da internet quando é ela que falta: o Tenancy também sai do ar.
  const sem = useContext(InternetAgora)?.tem === false;
  return (
    <section className="recibo">
      <span className="etq">{chegou ? (pedido.numero ? `Pedido ${pedido.numero}` : "Pedido") : sem ? "Sem internet" : "O Tenancy não respondeu"}</span>
      <Titulo palavra={chegou ? "Chegou" : "guardado"}>{chegou ? "Chegou na Novasce." : "Ficou guardado."}</Titulo>
      <p className="resumo">{chegou ? "A resposta volta aqui e nos avisos. Pode fechar." : `O pedido espera nesta máquina e sai sozinho quando ${sem ? "ela" : "ele"} voltar.`}</p>
      {/* A linha existe sempre, vazia, com a altura reservada: a resposta aparece sem mexer em nada. */}
      <span className="status" aria-live="polite">{pedido.tentando ? "Tentando mandar" : pedido.aviso}</span>
      <div className="acoes-pedir">
        <Botao variante="primario" onClick={() => void ponte.fecharJanela()}>Fechar</Botao>
        <Botao onClick={verPedidos}>Ver meus pedidos</Botao>
        {chegou ? <Botao onClick={pedido.outro}>Pedir outra coisa</Botao> : <Botao desligado={pedido.tentando ? "Tentando." : undefined} onClick={() => void pedido.tentar()}>Tentar agora</Botao>}
      </div>
    </section>
  );
}

export function PedirAjuda({ pedido, verPedidos }: { pedido: PedidoEmCurso; verPedidos: () => void }) {
  const [grande, setGrande] = useState(false);
  const { preparo, fase, texto, retrato } = pedido;
  if (fase === "chegou" || fase === "guardado") return <Recibo pedido={pedido} verPedidos={verPedidos} />;

  const enviando = fase === "enviando";
  const falta = !texto.trim() ? "Conte o que aconteceu primeiro." : !preparo ? "Um instante: preparando o que vai junto." : fase === "ouvindo" ? "Termine de falar primeiro." : enviando ? "Mandando." : undefined;
  return (
    <section className="pedir">
      <Titulo como="label" htmlFor="o-que">O que aconteceu?</Titulo>
      <div className="caixa-texto">
        <textarea id="o-que" value={texto} readOnly={enviando} onChange={(e) => pedido.setTexto(e.target.value)} />
        <span className="falar">
          <Botao tamanho="pequeno" desligado={enviando ? "Mandando." : undefined} onClick={() => void pedido.falar()}>{fase === "ouvindo" ? "Parar e escrever" : "Falar"}</Botao>
        </span>
      </div>
      <div className="retrato">
        <div className="moldura">
          {retrato ? <img src={retrato.imagem} alt="O retrato desta tela, como vai para a Novasce" /> : <span>{!preparo ? "Buscando o retrato" : preparo.retrato ? "Não vai" : "Sem retrato"}</span>}
        </div>
        <div className="retrato-texto">
          <span className="retrato-nome">O retrato desta tela</span>
          <p className="resumo">{!preparo || preparo.retrato ? "Tire se tiver algo particular aberto." : "Este pedido vai sem retrato."}</p>
          <div className="acoes-retrato">
            <Botao tamanho="pequeno" desligado={!preparo?.retrato ? "Não há retrato." : enviando ? "Mandando." : undefined} onClick={() => pedido.setComRetrato(!pedido.comRetrato)}>{preparo?.retrato && !pedido.comRetrato ? "Pôr de volta" : "Tirar"}</Botao>
            <Botao tamanho="pequeno" desligado={!retrato ? "Não há retrato." : undefined} onClick={() => setGrande(true)}>Ver grande</Botao>
          </div>
        </div>
      </div>
      <p className="resumo vai-junto">{preparo ? vaiJunto(preparo) : ""}</p>
      <div className="acoes-pedir">
        <Botao variante="primario" desligado={falta} onClick={() => void pedido.mandar()}>Mandar</Botao>
        <span className={`status ${pedido.aviso ? "erro" : ""}`} aria-live="polite">{enviando ? "Mandando para a Novasce" : fase === "ouvindo" ? "Ouvindo: clique em Parar e escrever" : pedido.aviso}</span>
      </div>
      {grande && retrato ? (
        <div className="retrato-grande" role="dialog" aria-modal="true" aria-label="O retrato desta tela" onKeyDown={(e) => e.key === "Escape" && setGrande(false)}>
          <img src={retrato.imagem} alt="O retrato desta tela, grande" />
          <Botao autoFocus onClick={() => setGrande(false)}>Fechar</Botao>
        </div>
      ) : null}
    </section>
  );
}
