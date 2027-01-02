import { Botao, Catavento, Frequencia, InternetAgora, Titulo, useNaVolta } from "@novasce/ui";
import { useContext, useEffect, useState, type ReactNode } from "react";
import { comVolta } from "./frases";
import * as ponte from "./ponte";
import { NOME_IA, type ErroVisao, type EstadoTela } from "./tipos";
import { usarCodigo } from "./usarCodigo";

type Item = { nome: string; detalhe: ReactNode; tom?: "alerta" | "erro"; botao?: { texto: string; acao: () => void } };
type Props = { estado: EstadoTela; atualizar: () => Promise<EstadoTela | null>; escolherIa: () => void };

function Grupo({ titulo, vazio, itens }: { titulo: string; vazio: string; itens: Item[] }) {
  return (
    <section className="grupo" aria-label={titulo}>
      <h2 className="etq teal">{titulo}</h2>
      {itens.length === 0 ? <p className="solto">{vazio}</p> : null}
      {itens.map((i) => (
        <div key={i.nome} className="grupo-item">
          <div className="grupo-texto"><b>{i.nome}</b><span className={i.tom}>{i.detalhe}</span></div>
          {i.botao ? <Botao tamanho="pequeno" aria-label={`${i.botao.texto}: ${i.nome}`} onClick={i.botao.acao}>{i.botao.texto}</Botao> : null}
        </div>
      ))}
    </section>
  );
}

/** Uma frase só, e verdadeira: o que segue sozinho, o que espera um toque e o que espera a internet. */
export function resumo({ fora, trazendo, parado, voltando, login }: { fora: boolean; trazendo: boolean; parado: boolean; voltando: boolean; login: boolean }): string {
  if (fora) return "Sem internet agora. O que já voltou está aqui; o resto espera ela voltar.";
  if (trazendo) return "O brain e os espaços estão chegando. Os logins são pedidos de novo de propósito, por segurança.";
  if (parado) return "O que tem botão espera um toque seu. O resto chega sozinho.";
  if (voltando) return "Pode começar a trabalhar: o que está voltando chega sozinho. Os logins são pedidos de novo de propósito, por segurança.";
  return login ? "Falta entrar de novo. É pedido de propósito, por segurança." : "O que mora na nuvem já voltou. Falta só entrar de novo nos aplicativos.";
}

export function DeVolta({ estado, atualizar, escolherIa }: Props) {
  const [trazendo, setTrazendo] = useState(false);
  const [erro, setErro] = useState<ErroVisao | null>(null);
  const [google, setGoogle] = useState<{ esperando: boolean; erro: string }>({ esperando: false, erro: "" });

  useEffect(() => {
    const t = window.setInterval(() => void atualizar(), 2000);
    return () => window.clearInterval(t);
  }, [atualizar]);

  /** Traz o brain e os espaços de que a pessoa participa. O que já veio não vem de novo. */
  const trazer = async () => {
    setErro(null);
    setTrazendo(true);
    try {
      const agora = (await atualizar()) ?? estado;
      if (!agora.brainRepo) await ponte.brainCriar();
      const slugs = agora.espacos.filter((e) => e.estado === "trazer").map((e) => e.slug);
      if (slugs.length) await ponte.espacosTrazer(slugs, false);
    } catch (e) {
      setErro(e as ErroVisao);
    }
    await atualizar();
    setTrazendo(false);
  };
  const { f, pedir, tentar } = usarCodigo(ponte.githubIniciar, ponte.githubEsperar, () => void trazer(), false);
  const internet = useContext(InternetAgora);
  const fora = internet?.tem === false;
  useNaVolta(erro?.tipo === "sem-internet", () => void trazer());

  const conectarGoogle = async () => {
    setGoogle({ esperando: true, erro: "" });
    try {
      await ponte.googleConectar();
      setGoogle({ esperando: false, erro: "" });
      await atualizar();
    } catch (e) {
      setGoogle({ esperando: false, erro: (e as ErroVisao).mensagem });
    }
  };

  const voltou: Item[] = [{ nome: "Tenancy", detalhe: estado.pessoa?.email ?? "a sua conta" }];
  const voltando: Item[] = [];
  const login: Item[] = [];

  // Sem internet a lista dos espaços não chega, e calar sobre eles pareceria que não há nenhum.
  if (fora && estado.espacos.length === 0) voltando.push({ nome: "Espaços", detalhe: "sem internet para ver quais são os seus", tom: "alerta" });
  const faltam = estado.espacos.filter((e) => e.estado === "trazer").map((e) => e.nome);
  const trazidos = estado.espacos.filter((e) => e.estado === "trazido").map((e) => e.nome);
  if (estado.brainRepo) voltou.push({ nome: "O seu brain", detalhe: "na pasta Brain" });
  if (trazidos.length) voltou.push({ nome: "Espaços", detalhe: trazidos.join(", ") });
  if (estado.githubLogin) {
    const nome = estado.brainRepo ? "Espaços" : "O seu brain";
    if (trazendo) voltando.push({ nome, detalhe: "trazendo do GitHub. Deixe esta janela aberta" });
    else if (!estado.brainRepo || faltam.length)
      voltando.push({ nome, detalhe: erro ? comVolta(erro, internet) : (estado.brainRepo ? faltam.join(", ") : "ainda não veio"), tom: erro ? "erro" : undefined, botao: { texto: erro ? "Tentar de novo" : "Trazer", acao: () => void trazer() } });
  } else {
    login.push({
      nome: "GitHub",
      ...(f.fase === "esperando" ? { detalhe: f.semRede ? "sem internet, o código continua valendo e segue sozinho na volta" : <><span className="mono">{f.codigo.codigo}</span> aprove no navegador</>, tom: f.semRede ? "erro" as const : undefined }
        : f.fase === "erro" ? { detalhe: comVolta(f.erro, internet), tom: "erro" as const, botao: { texto: "Tentar de novo", acao: tentar } }
        : f.fase === "parado" ? { detalhe: "traz o seu brain e os espaços", botao: { texto: "Entrar", acao: () => void pedir() } }
        : { detalhe: "pedindo um código" }),
    });
  }

  const docs = estado.sincronizar?.documentos;
  if (!estado.googleConectado)
    login.push({ nome: "Google", detalhe: google.esperando ? "entre no navegador que abriu" : google.erro || "traz os seus documentos", tom: google.erro ? "erro" : undefined, botao: google.esperando ? undefined : { texto: google.erro ? "Tentar de novo" : "Entrar", acao: () => void conectarGoogle() } });
  else if (docs?.estado === "salvo") voltou.push({ nome: "Documentos", detalhe: "do seu Google Drive" });
  // Antes do problema: sem internet, o serviço anota a frase de quem já tem os arquivos aqui, e na volta ela é falsa.
  else if (fora) voltando.push({ nome: "Documentos", detalhe: "sem internet. Continua sozinho quando ela voltar", tom: "alerta" });
  else if (docs?.estado === "problema") voltando.push({ nome: "Documentos", detalhe: docs.mensagem ?? "com problema", tom: "alerta" });
  else if (docs?.estado === "desligado") voltando.push({ nome: "Documentos", detalhe: "ainda não começou. Começa sozinho" });
  else
    voltando.push({
      nome: "Documentos",
      detalhe: docs?.estado === "subindo" && docs.progresso !== null ? <span className="andamento"><span className="barra"><span style={{ width: `${docs.progresso}%` }} /></span><span className="mono">{docs.progresso}%</span></span> : "trazendo do Google Drive",
    });

  if (estado.iasInstaladas.length) for (const ia of estado.iasInstaladas) login.push({ nome: NOME_IA[ia], detalhe: "entre com a sua conta", botao: { texto: "Entrar", acao: () => void ponte.iaAbrirWeb(ia) } });
  else login.push({ nome: "A sua IA", detalhe: "instale e entre de novo", botao: { texto: "Escolher", acao: escolherIa } });
  login.push({ nome: "Senhas", detalhe: "no Bitwarden", botao: { texto: "Abrir", acao: () => void ponte.abrirBitwarden() } });

  return (
    <div className="volta">
      <div className="alto">
        <Catavento tamanho={48} cor="var(--teal)" />
        <div>
          <Titulo palavra="volta">{estado.pessoa ? `Que bom ter você de volta, ${estado.pessoa.firstName}.` : "Que bom ter você de volta."}</Titulo>
          <p>Este computador é novo. Aqui está o que já voltou e o que falta.</p>
        </div>
        <Frequencia className="alto-onda" />
      </div>
      <div className="grupos">
        <Grupo titulo="Já voltou" vazio="" itens={voltou} />
        <Grupo titulo="Está voltando" vazio="Nada no caminho agora." itens={voltando} />
        <Grupo titulo="Pede login de novo" vazio="Nada. Está tudo ligado." itens={login} />
      </div>
      <section className="antiga" aria-label="A máquina antiga">
        <p><b>A máquina antiga.</b> Downloads e o que ainda não tinha subido ficaram nela, e não voltam sozinhos. Está com você? Copie para Documentos e devolva a quem cuida das máquinas. Sumiu? Marque como perdida, em Seus computadores.</p>
        <Botao tamanho="pequeno" aria-label="Ver os seus computadores no Tenancy" onClick={() => void ponte.abrirTenancy("/minha-conta")}>Seus computadores</Botao>
      </section>
      <p className="solto" role="status">{resumo({ fora, trazendo, parado: voltando.some((i) => i.botao), voltando: voltando.length > 0, login: !estado.githubLogin || !estado.googleConectado })}</p>
      <div className="acoes">
        <Botao variante="primario" onClick={async () => { await ponte.deVoltaConcluir(); await ponte.fechar(); }}>Abrir a mesa</Botao>
      </div>
    </div>
  );
}
