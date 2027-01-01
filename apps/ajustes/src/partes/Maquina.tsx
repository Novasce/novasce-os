import { Botao, Campo, quemCuidaDela } from "@novasce/ui";
import { useEffect, useState, type FormEvent } from "react";
import { useLeitura, usePedido, type Pedido } from "../leitura";
import { Moldura } from "../Moldura";
import * as ponte from "../ponte";
import { ACESSOS, DE_QUEM, NO_MEIO, notaDoAcesso } from "../textos";
import type { Acesso, EstadoMaquina, Qual } from "../tipos";

const SO_ADMINISTRA = "Só quem administra a máquina muda isto";
const TODOS = Object.keys(ACESSOS) as Qual[];

/** Por que os botões estão parados, se estão. */
const parado = (m: EstadoMaquina, p: Pedido) => (!m.administra ? SO_ADMINISTRA : p.fazendo ? "Espere o pedido terminar" : undefined);

export function Maquina({ semRede }: { semRede: boolean }) {
  const leitura = useLeitura(ponte.maquinaLer, 60_000);
  const cuida = useLeitura(ponte.maquinaCuida, 60_000);
  const pedido = usePedido("maquina", leitura);
  const [acessos, setAcessos] = useState<Acesso[] | null>(null);
  const m = leitura.dados;
  return (
    <Moldura
      parte="maquina"
      titulo="A conta da máquina"
      resumo={m && !m.administra ? "Ela trabalha com o nome dela. Quem muda isto é quem administra a máquina." : "Ela trabalha com o nome dela, e não com o de uma pessoa."}
      leitura={leitura}
      pedido={pedido}
      semRede={semRede ? "Sem internet. O nome e os acessos mudam aqui do mesmo jeito." : null}
      esqueleto={6}
      completos={false}
    >
      {m ? (
        <div className="maquina">
          <Dados m={m} pedido={pedido} aoGuardar={() => setAcessos(null)} />
          <dl className="versoes">
            <div className="linha"><dt>Quem cuida dela</dt><dd>{quemCuidaDela(cuida.dados?.cuida ?? (cuida.falha ? { tipo: "nao-sei" } : null)).replace(/\.$/, "")}</dd></div>
            <div className="linha"><dt>O número, que não muda</dt><dd>{m.numero}</dd></div>
            <div className="linha"><dt>No Tenancy</dt><dd>{noTenancy(m, cuida.dados?.noTenancy ?? null)}</dd></div>
          </dl>
          <Acessos m={m} pedido={pedido} acessos={acessos} aoVer={setAcessos} />
        </div>
      ) : null}
    </Moldura>
  );
}

function noTenancy(m: EstadoMaquina, nome: string | null): string {
  if (nome === null) return "Não sei agora";
  return nome === m.nome ? `Aparece como ${nome}` : `Aparece como ${nome}. Troque lá, em Máquinas`;
}

function Dados({ m, pedido, aoGuardar }: { m: EstadoMaquina; pedido: Pedido; aoGuardar: () => void }) {
  // Nulo: a pessoa não mexeu, e vale o que está guardado.
  const [nome, setNome] = useState<string | null>(null);
  const [email, setEmail] = useState<string | null>(null);
  const agora = { nome: (nome ?? m.nome ?? "").trim(), email: (email ?? m.email ?? "").trim() };
  const guardando = pedido.fazendo === "guardar";
  const guardar = async (e: FormEvent) => {
    e.preventDefault();
    if (parado(m, pedido) || !agora.nome) return;
    const falha = await pedido.fazer("guardar", async () =>
      (await ponte.maquinaGravar(agora.nome, agora.email))
        ? `Guardado. O que ela gravar no git sai como ${agora.nome}.`
        : "Nome guardado. Sem e-mail, o autor do git ficou como estava.",
    );
    if (falha) return;
    setNome(null);
    setEmail(null);
    // O autor do git pode ter mudado: o que foi conferido antes não vale mais.
    aoGuardar();
  };
  return (
    <form className="dados" onSubmit={(e) => void guardar(e)}>
      <Campo rotulo="Nome" value={nome ?? m.nome ?? ""} maxLength={40} disabled={!m.administra} autoComplete="off" onChange={(e) => setNome(e.target.value)} mensagem={m.nome ? "" : "Ela ainda não tem nome."} />
      <Campo rotulo="E-mail" inputMode="email" value={email ?? m.email ?? ""} disabled={!m.administra} autoComplete="off" onChange={(e) => setEmail(e.target.value)} mensagem={m.email ? "" : "Falta o e-mail: o autor do git não mudou."} />
      <Botao type="submit" variante="primario" className="guardar" desligado={parado(m, pedido) ?? (agora.nome ? undefined : "Falta o nome")}>{guardando ? "Guardando" : "Guardar"}</Botao>
    </form>
  );
}

/** Há uma rodada dos agentes agora? Lido de novo enquanto a pessoa decide. `null`: ainda não veio. */
function useRodada(olhando: boolean): boolean | null {
  const [rodada, setRodada] = useState<boolean | null>(null);
  useEffect(() => {
    setRodada(null);
    if (!olhando) return undefined;
    let vale = true;
    // Sem resposta, avisa: é o lado que não surpreende ninguém.
    const ler = () => void ponte.maquinaRodada().then((r) => vale && setRodada(r)).catch(() => vale && setRodada(true));
    ler();
    const relogio = setInterval(ler, 3000);
    return () => {
      vale = false;
      clearInterval(relogio);
    };
  }, [olhando]);
  return rodada;
}

function Acessos({ m, pedido, acessos, aoVer }: { m: EstadoMaquina; pedido: Pedido; acessos: Acesso[] | null; aoVer: (a: Acesso[]) => void }) {
  const [confirma, setConfirma] = useState<Qual | null>(null);
  const rodada = useRodada(confirma !== null);
  const travado = parado(m, pedido);
  const conferir = () => {
    setConfirma(null);
    void pedido.fazer("conferir", async () => {
      aoVer(await ponte.maquinaAcessos());
      return "Conferido agora.";
    });
  };
  const tirar = async (qual: Qual) => {
    await pedido.fazer(`tirar ${qual}`, async () => {
      aoVer(await ponte.maquinaTirar(qual));
      return `${ACESSOS[qual].nome}: saiu desta máquina. Lá fora nada mudou.`;
    });
    setConfirma(null);
  };
  const abrir = (qual: Qual) => void pedido.fazer(`abrir ${qual}`, () => ponte.maquinaAbrir(qual));
  return (
    <section aria-label="Os acessos dela">
      <div className="cabeca-acessos">
        <div>
          <h2 className="etq">Os acessos dela</h2>
          <p className="nota-linha">{acessos ? "Tirar vale só para esta máquina." : "Conferir de quem são pede a senha de administrador."}</p>
        </div>
        <Botao tamanho="pequeno" className="conferir" desligado={travado} onClick={conferir}>{pedido.fazendo === "conferir" ? "Conferindo" : acessos ? "Conferir de novo" : "Conferir"}</Botao>
      </div>
      <ul className="acessos">
        {TODOS.map((qual) => {
          const a = acessos?.find((x) => x.qual === qual) ?? null;
          const t = ACESSOS[qual];
          const certeza = confirma === qual;
          const tirando = pedido.fazendo === `tirar ${qual}`;
          return (
            <li key={qual} className="acesso">
              <div className="o-acesso">
                <p className="cima"><span>{t.nome}</span><span className={`de de--${a?.de ?? "nao-sei"}`}>{DE_QUEM[a?.de ?? "nao-sei"]}</span></p>
                <p className={certeza ? "nota-acesso atencao" : "nota-acesso"} title={a?.conta ?? undefined}>{certeza ? [rodada ? NO_MEIO : null, t.para].filter(Boolean).join(" ") : notaDoAcesso(qual, a)}</p>
              </div>
              <div className="lado-a">
                {certeza ? (
                  <Botao tamanho="pequeno" variante="primario" desligado={travado ?? (rodada === null ? "Vendo se os agentes estão numa rodada" : undefined)} onClick={() => void tirar(qual)}>{tirando ? "Tirando" : "Sim, tirar"}</Botao>
                ) : a?.abre ? (
                  <Botao tamanho="pequeno" desligado={pedido.fazendo ? travado : undefined} aria-label={`Abrir a página de ${t.nome}`} onClick={() => abrir(qual)}>Abrir</Botao>
                ) : null}
              </div>
              <div className="lado-b">
                {/* O "Agora não" cai no lugar do primeiro toque: dois toques sem querer não tiram nada. */}
                {certeza ? (
                  <Botao tamanho="pequeno" autoFocus desligado={travado} onClick={() => setConfirma(null)}>Agora não</Botao>
                ) : a?.sai ? (
                  <Botao tamanho="pequeno" desligado={travado} aria-label={`Tirar desta máquina: ${t.nome}`} onClick={() => { pedido.limpar(); setConfirma(qual); }}>Tirar desta máquina</Botao>
                ) : null}
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
