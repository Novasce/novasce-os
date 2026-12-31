import { FICHAS_DA_CENTRAL, GUIAS_DA_CENTRAL, buscar, fichaPorId, guiaPorId, telaPorId } from "@novasce/ajuda";
import { Botao, Frequencia, Titulo } from "@novasce/ui";
import { useEffect, useRef, useState } from "react";
import { Detalhe } from "./Detalhe";
import { Esqueci } from "./Esqueci";
import { Loja } from "./Loja";
import { MeusPedidos } from "./MeusPedidos";
import { PedirAjuda } from "./PedirAjuda";
import * as ponte from "./ponte";
import { Senhas } from "./Senhas";
import type { Novidade, TelaInicial } from "./tipos";
import { usePedido } from "./usePedido";
import { useRespostas } from "./useRespostas";

type Parte = "tela" | "guias" | "pedir" | "meus";
/** O que se abre por cima da parte. O Voltar devolve à parte, ou à busca. */
type Aberto = { tipo: "detalhe"; alvo: string } | { tipo: "loja" | "senhas" | "esqueci" } | null;

const PARTES: [Parte, string][] = [["tela", "Nesta tela"], ["guias", "Guias"], ["pedir", "Pedir ajuda"], ["meus", "Meus pedidos"]];

const parteInicial = (t: TelaInicial): Parte => (t.modo === "pedir" ? "pedir" : "tela");
function abertoInicial(t: TelaInicial): Aberto {
  if (t.modo === "detalhe" && t.detalhe) return { tipo: "detalhe", alvo: t.detalhe };
  if (t.modo === "loja" || t.modo === "senhas" || t.modo === "esqueci") return { tipo: t.modo };
  return null;
}

export function Central({ inicial }: { inicial: TelaInicial }) {
  const [parte, setParte] = useState<Parte>(parteInicial(inicial));
  const [aberto, setAberto] = useState<Aberto>(abertoInicial(inicial));
  const [termo, setTermo] = useState("");
  const [novas, setNovas] = useState<Novidade[]>([]);
  const pedido = usePedido();
  const respostas = useRespostas();
  const chamada = useRef(inicial);
  const { reabrir } = pedido;
  useEffect(() => {
    if (chamada.current === inicial) return;
    chamada.current = inicial;
    setParte(parteInicial(inicial));
    setAberto(abertoInicial(inicial));
    setTermo("");
    reabrir();
  }, [inicial, reabrir]);
  useEffect(() => {
    void ponte.novidades().then(setNovas).catch(() => setNovas([]));
  }, []);
  const janela = aberto?.tipo === "loja" ? "Loja" : aberto?.tipo === "senhas" ? "Senhas" : "Ajuda";
  useEffect(() => void ponte.nomeDaJanela(janela), [janela]);
  const ir = (p: Parte) => {
    setParte(p);
    setAberto(null);
    setTermo("");
  };
  const voltar = () => setAberto(null);
  const abrir = (alvo: string) => setAberto({ tipo: "detalhe", alvo });
  const procurando = !aberto && Boolean(termo.trim());
  const tela = telaPorId(inicial.tela);
  const resultados = buscar(termo);

  let corpo: JSX.Element;
  if (aberto?.tipo === "detalhe") corpo = <Detalhe alvo={aberto.alvo} voltar={voltar} />;
  else if (aberto?.tipo === "loja") corpo = <Loja voltar={voltar} abrirFicha={(id) => abrir(`ficha:${id}`)} />;
  else if (aberto?.tipo === "senhas") corpo = <Senhas voltar={voltar} />;
  else if (aberto?.tipo === "esqueci") corpo = <Esqueci voltar={voltar} />;
  else if (procurando)
    corpo = (
      <div className="lista">
        {resultados.length === 0 ? <p className="resumo">Nada com essas palavras. Tente outra, ou peça ajuda.</p> : null}
        {resultados.map((r) => (
          <button key={`${r.tipo}:${r.id}`} type="button" className="item" onClick={() => abrir(`${r.tipo}:${r.id}`)}>
            <b>{r.titulo}</b>
            <span>{r.trecho}</span>
          </button>
        ))}
      </div>
    );
  else if (parte === "tela")
    corpo = (
      <section className="nesta-tela">
        <span className="etq teal">Nesta tela: {tela.nome}</span>
        <Titulo>{tela.titulo}</Titulo>
        <p className="resumo">{tela.resumo}</p>
        <div className="lista">
          {tela.perguntas.map((p, n) => (
            <button key={p.titulo} type="button" className="item caixa" onClick={() => abrir(`pergunta:${tela.tela}#${n}`)}>{p.titulo}</button>
          ))}
        </div>
        <div className="novidades">
          <span className="etq">Novidades</span>
          <p className="resumo">{novas[0] ? <><b>{novas[0].versao}</b>: {novas[0].linha}</> : "Sem novidades nesta versão."}</p>
        </div>
      </section>
    );
  else if (parte === "guias")
    corpo = (
      <section className="guias">
        <Titulo>Guias</Titulo>
        <div className="lista linhas">
          {GUIAS_DA_CENTRAL.map((id, n) => (
            <button key={id} type="button" className={`item ${n === 0 ? "forte" : ""}`} onClick={() => abrir(`guia:${id}`)}>{guiaPorId(id)!.titulo}</button>
          ))}
        </div>
        <span className="etq">Fichas</span>
        <div className="fichas">
          {FICHAS_DA_CENTRAL.map((id) => (
            <Botao key={id} tamanho="pequeno" onClick={() => abrir(`ficha:${id}`)}>{fichaPorId(id)!.nome}</Botao>
          ))}
        </div>
      </section>
    );
  else if (parte === "pedir") corpo = <PedirAjuda pedido={pedido} verPedidos={() => ir("meus")} />;
  else corpo = <MeusPedidos pedirAjuda={() => ir("pedir")} respostas={respostas} />;

  return (
    <div className="central">
      <aside className="lado">
        <input className="busca" aria-label="Buscar na ajuda" placeholder="Buscar na ajuda" value={termo} onChange={(e) => { setTermo(e.target.value); setAberto(null); }} />
        <nav className="partes" aria-label="Partes da ajuda">
          {PARTES.map(([id, nome]) => (
            <button key={id} type="button" className="item" aria-current={!procurando && janela === "Ajuda" && parte === id ? "page" : undefined} onClick={() => ir(id)}>{nome}</button>
          ))}
        </nav>
        <div className="atalhos">
          <button type="button" className="link" aria-current={janela === "Loja" ? "page" : undefined} onClick={() => setAberto({ tipo: "loja" })}>Loja</button>
          <button type="button" className="link" aria-current={janela === "Senhas" ? "page" : undefined} onClick={() => setAberto({ tipo: "senhas" })}>Senhas</button>
          <button type="button" className="link" onClick={() => void ponte.abrirComecar()}>Abrir o Começar</button>
        </div>
        <Frequencia className="onda-central" acorda={`${inicial.tela} ${parte}`} />
      </aside>
      <main className="palco" key={`${parte} ${aberto?.tipo ?? ""}`}>{corpo}</main>
    </div>
  );
}
