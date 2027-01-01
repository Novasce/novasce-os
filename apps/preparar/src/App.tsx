import { useEffect, useReducer, useRef, useState } from "react";
import { Botao, Catavento, Frequencia, Titulo } from "@novasce/ui";
import { api, frase } from "./api";
import { anotacao, estadoDe, lateral, reduzir, type Inicio } from "./estado";
import { PassoDono } from "./passos/PassoDono";
import { PassoNome } from "./passos/PassoNome";
import { PassoPapel } from "./passos/PassoPapel";
import { PassoPronto } from "./passos/PassoPronto";
import { PassoRede } from "./passos/PassoRede";
import { PassoRegistro } from "./passos/PassoRegistro";

/** Primeiro pergunta em que ponto a pessoa estava; só então mostra a pergunta. */
export function App() {
  const [inicio, setInicio] = useState<Inicio | null>(null);
  const [erro, setErro] = useState("");
  const [vez, setVez] = useState(0);

  useEffect(() => {
    api.comecar().then(setInicio).catch((e) => setErro(frase(e)));
  }, [vez]);

  if (inicio) return <Perguntas inicio={inicio} />;
  return (
    <main className="abrindo">
      {!erro && <p className="texto abrindo__texto">Vendo em que pergunta você parou.</p>}
      {erro && (
        <section className="passo">
          <Titulo tamanho="grande">Não abriu</Titulo>
          <p className="texto">{erro}</p>
          <div className="acoes acoes--meio">
            <Botao variante="primario" onClick={() => { setErro(""); setVez((v) => v + 1); }}>Tentar de novo</Botao>
          </div>
        </section>
      )}
    </main>
  );
}

function Perguntas({ inicio }: { inicio: Inicio }) {
  const [estado, despachar] = useReducer(reduzir, inicio, estadoDe);
  const { passo, registro } = anotacao(estado);
  const anotado = useRef(`${passo} ${registro}`);

  useEffect(() => {
    const agora = `${passo} ${registro}`;
    if (anotado.current === agora) return;
    anotado.current = agora;
    void api.avancar(passo, registro).catch(() => undefined);
  }, [passo, registro]);

  const voltar = () => despachar({ tipo: "voltar-ao-papel" });
  return (
    <div className="preparar">
      <aside className="lateral">
        <Catavento tamanho={60} cor="var(--nv-teal)" />
        <p className="lateral__titulo">Preparar esta máquina</p>
        <ol className="lateral__passos">
          {lateral(estado).map((item) => (
            <li
              key={item.passo}
              className={`lateral__passo lateral__passo--${item.situacao}`}
              aria-current={item.situacao === "agora" ? "step" : undefined}
            >
              {item.texto}
            </li>
          ))}
        </ol>
        <Frequencia className="lateral__onda" acorda={estado.passo} />
      </aside>
      <main className="conteudo">
        {estado.passo === "papel" && <PassoPapel atual={estado.papel} aoDefinir={(papel, nome) => despachar({ tipo: "papel-definido", papel, nome })} />}
        {estado.passo === "rede" && <PassoRede aoConectar={(rede) => despachar({ tipo: "rede-pronta", rede })} aoVoltar={voltar} />}
        {estado.passo === "registro" && <PassoRegistro registro={estado.registro} refazendo={estado.refazendo} despachar={despachar} />}
        {estado.passo === "dono" && estado.papel === "autonoma" && !estado.criandoConta && (
          <PassoNome numero={estado.nome} conta={estado.conta} contas={estado.contas} despachar={despachar} />
        )}
        {estado.passo === "dono" && estado.papel && (estado.papel !== "autonoma" || estado.criandoConta) && (
          <PassoDono
            papel={estado.papel}
            registrado={estado.registro.tipo === "aprovado"}
            pessoaDeAntes={estado.pessoa}
            contas={estado.contas}
            despachar={despachar}
          />
        )}
        {estado.passo === "pronto" && estado.papel && <PassoPronto papel={estado.papel} registrado={estado.registro.tipo !== "depois"} nome={estado.nome} aviso={estado.aviso} />}
      </main>
    </div>
  );
}
