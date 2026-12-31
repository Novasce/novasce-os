import { Botao, InternetAgora, useNaVolta } from "@novasce/ui";
import { useContext, useState } from "react";
import { comVolta, lista } from "./frases";
import { Marca } from "./Marca";
import * as ponte from "./ponte";
import { Estado, FichaAoLado, Passo } from "./Passo";
import type { ErroVisao, EstadoTela } from "./tipos";
import { usarCodigo } from "./usarCodigo";

type Etapa = "conectar" | "criar" | "trazer";

/** O que ainda falta neste passo. Sai do estado guardado, então o que já foi feito não se repete. */
export function oQueFalta(e: EstadoTela, algumEspaco: boolean): Etapa[] {
  const falta: Etapa[] = [];
  if (!e.githubLogin) falta.push("conectar");
  if (!e.brainRepo) falta.push("criar");
  if (algumEspaco) falta.push("trazer");
  return falta;
}

/** Curto de propósito: quais são já está marcado na lista, e o botão tem largura fixa. */
export function rotuloTrazer(espacos: number, kit: boolean): string {
  if (espacos) return kit ? "Trazer os espaços e o kit" : "Trazer os espaços";
  return kit ? "Trazer o kit" : "Continuar";
}

type Props = { estado: EstadoTela; atualizar: () => Promise<EstadoTela | null>; aoTerminar: () => void };

export function Passo3({ estado, atualizar, aoTerminar }: Props) {
  // Os espaços vêm marcados: guarda-se só o que a pessoa desmarcou.
  const [fora, setFora] = useState<string[]>([]);
  const [semKit, setSemKit] = useState(false);
  const [etapa, setEtapa] = useState<Etapa | "parado" | "feito">("parado");
  const [plano, setPlano] = useState<Etapa[]>([]);
  const [erro, setErro] = useState<ErroVisao | null>(null);

  const kit = estado.kitDisponivel && !semKit;
  const trazer = estado.espacos.filter((e) => e.estado === "trazer" && !fora.includes(e.slug));
  const algum = trazer.length > 0 || kit;

  const seguir = async () => {
    setErro(null);
    try {
      const agora = (await atualizar()) ?? estado;
      if (!agora.githubLogin) {
        setEtapa("conectar");
        void pedir();
        return;
      }
      if (!agora.brainRepo) {
        setEtapa("criar");
        await ponte.brainCriar();
      }
      if (algum) {
        setEtapa("trazer");
        await ponte.espacosTrazer(trazer.map((e) => e.slug), kit);
      } else {
        await ponte.espacosAgoraNao();
      }
      await atualizar();
      setEtapa("feito");
    } catch (e) {
      setErro(e as ErroVisao);
      setEtapa("parado");
      await atualizar();
    }
  };
  const { f, pedir, tentar } = usarCodigo(ponte.githubIniciar, ponte.githubEsperar, () => void seguir(), false);
  const internet = useContext(InternetAgora);

  const comecar = () => {
    const falta = oQueFalta(estado, algum);
    setPlano(falta);
    // O retorno aparece no clique: reler o estado pode levar segundos com a rede ruim, e outro clique não conta.
    if (falta.length) setEtapa(falta[0]);
    void seguir();
  };
  useNaVolta(erro?.tipo === "sem-internet", comecar);

  if (!estado.githubConfigurado) {
    return (
      <Passo
        etiqueta="Passo 3 de 3" titulo="O seu brain" palavra="brain"
        para="Uma pasta de notas só sua, privada, guardada no seu GitHub."
        lado={<FichaAoLado id="brain" />}
        estado={<Estado tom="alerta">O GitHub ainda não foi ligado ao Novasce OS pela Novasce.</Estado>}
        acoes={<Botao variante="primario" onClick={() => void ponte.fechar()}>Pular por agora</Botao>}
      >
        <p className="solto">O resto do computador funciona normalmente. Quando a Novasce ligar, o Começar volta neste passo.</p>
      </Passo>
    );
  }

  const falhou = erro ?? (f.fase === "erro" ? f.erro : null);
  const andando = etapa !== "parado" && etapa !== "feito" && !falhou;
  const codigo = f.fase === "esperando" ? f.codigo : undefined;
  const semRede = falhou?.tipo === "sem-internet" || (f.fase === "esperando" && f.semRede);
  const n = plano.length > 1 ? `${plano.indexOf(etapa as Etapa) + 1} de ${plano.length}: ` : "";
  const frase = (t: string) => (n ? n + t : t.charAt(0).toUpperCase() + t.slice(1));

  const principal = () => {
    if (etapa === "feito") return <Botao variante="primario" onClick={aoTerminar}>Continuar</Botao>;
    if (erro) return <Botao variante="primario" onClick={comecar}>Tentar de novo</Botao>;
    if (falhou) return <Botao variante="primario" onClick={tentar}>{falhou.tipo === "recusado" ? "Pedir outro código" : "Tentar de novo"}</Botao>;
    if (codigo) return <Botao variante="primario" onClick={() => void ponte.abrirUrl(codigo.url)}>Abrir o GitHub de novo</Botao>;
    const rotulo = !estado.githubLogin ? "Conectar o GitHub e criar" : !estado.brainRepo ? "Criar o meu brain" : rotuloTrazer(trazer.length, kit);
    return <Botao variante="primario" desligado={andando ? "Já está andando." : undefined} onClick={comecar}>{rotulo}</Botao>;
  };

  const oQueHouve = () => {
    if (falhou) return <Estado tom="erro">{comVolta(falhou, internet)}</Estado>;
    if (etapa === "feito") return <Estado tom="ok">{`Feito. As suas notas estão na pasta Brain${estado.espacos.some((e) => e.estado === "trazido") ? ", e os espaços, na pasta Espaços" : ""}.`}</Estado>;
    if (etapa === "criar") return <Estado tom="alerta" andando>{frase("criando o seu brain no GitHub e trazendo para cá.")}</Estado>;
    if (etapa === "trazer") return <Estado tom="alerta" andando>{frase(`trazendo ${lista([...trazer.map((e) => `o ${e.nome}`), ...(kit ? ["o kit"] : [])])}.`)}</Estado>;
    if (etapa === "conectar" && semRede) return <Estado tom="erro" andando>Sem internet. O código continua valendo, e o Começar segue sozinho quando ela voltar.</Estado>;
    if (codigo) return <Estado tom="alerta" andando>{frase("esperando você aprovar no navegador.")}</Estado>;
    if (etapa === "conectar") return <Estado andando>{frase("pedindo um código ao GitHub.")}</Estado>;
    if (estado.brainRepo) return <Estado>O seu brain já está pronto. Faltam os espaços do time.</Estado>;
    return <Estado>{estado.githubLogin ? "O GitHub já está conectado. Falta criar o brain." : "O navegador abre com um código. Você confere e aprova, sem digitar senha aqui."}</Estado>;
  };

  return (
    <Passo
      etiqueta="Passo 3 de 3"
      titulo="O seu brain"
      palavra="brain"
      para="Uma pasta de notas só sua, privada, guardada no seu GitHub. Ela salva sozinha, e a sua IA trabalha dentro dela."
      lado={<FichaAoLado id="brain" />}
      estado={oQueHouve()}
      acoes={
        <>
          {principal()}
          {semRede ? <Botao onClick={() => void ponte.abrirWifi()}>Abrir o Wi-Fi</Botao>
          : erro && estado.brainRepo ? <Botao onClick={async () => { await ponte.espacosAgoraNao(); aoTerminar(); }}>Seguir sem os espaços</Botao>
          : !estado.githubLogin ? <button type="button" className="link" onClick={() => void ponte.abrirUrl("https://github.com/signup")}>Não tenho conta: criar no GitHub, de graça</button>
          : null}
        </>
      }
    >
      <div className="caixa-codigo">
        {codigo ? (
          <><span className="mono codigo">{codigo.codigo}</span><button type="button" className="link" onClick={() => void ponte.copiar(codigo.codigo)}>Copiar o código</button></>
        ) : (
          <span><b>{estado.brainRepo ?? (estado.githubLogin ? "GitHub conectado" : "O código aparece aqui")}</b><br />{estado.brainRepo ? "o seu brain, privado, só seu" : estado.githubLogin ? `conta ${estado.githubLogin}` : "confira se é o mesmo do navegador"}</span>
        )}
      </div>
      <span className="etq">Espaços do time, para trazer junto. Um espaço nunca lê o seu brain.</span>
      <div className="espacos">
        {estado.espacos.length === 0 && !estado.kitDisponivel ? <p className="solto">Nenhum espaço do time para trazer agora.</p> : null}
        {estado.espacos.map((e) => {
          if (e.estado === "fora") return <div key={e.slug} className="linha-espaco fora" aria-disabled="true"><Marca ligada={false} /><span><b>{e.nome}</b> {e.descricao}</span></div>;
          const ligado = e.estado === "trazido" || !fora.includes(e.slug);
          return (
            <button key={e.slug} type="button" className={`linha-espaco ${ligado ? "sel" : ""}`} aria-pressed={ligado} disabled={e.estado === "trazido" || andando} onClick={() => setFora((x) => (x.includes(e.slug) ? x.filter((s) => s !== e.slug) : [...x, e.slug]))}>
              <Marca ligada={ligado} /><span><b>{e.nome}</b> {e.estado === "trazido" ? "já está neste computador" : e.descricao}</span>
            </button>
          );
        })}
        {estado.kitDisponivel ? (
          <button type="button" className={`linha-espaco ${kit ? "sel" : ""}`} aria-pressed={kit} disabled={andando || etapa === "feito"} onClick={() => setSemKit(kit)}>
            <Marca ligada={kit} /><span><b>Kit da sua frente</b> chega pelo Tenancy</span>
          </button>
        ) : null}
      </div>
    </Passo>
  );
}
