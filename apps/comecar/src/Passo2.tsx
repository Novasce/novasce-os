import { Botao, InternetAgora, useNaVolta } from "@novasce/ui";
import { useContext, useState } from "react";
import { comVolta, lista } from "./frases";
import { Marca } from "./Marca";
import * as ponte from "./ponte";
import { Estado, FichaAoLado, Passo } from "./Passo";
import { NOME_IA, type ErroVisao, type EstadoTela } from "./tipos";

const IAS = [
  { id: "claude", nome: "Claude", quem: "Para quem assina o Claude, da Anthropic." },
  { id: "chatgpt", nome: "Codex (OpenAI)", quem: "Para quem assina o ChatGPT." },
  { id: "gemini", nome: "Gemini (Google)", quem: "Para quem assina o Gemini." },
];

type Fase = { tipo: "parado" } | { tipo: "instalando"; ia: string; n: number; total: number } | { tipo: "erro"; erro: ErroVisao };

const nomes = (ids: string[]) => lista(ids.map((ia) => NOME_IA[ia]));

export function Passo2({ estado, aoTerminar }: { estado: EstadoTela; aoTerminar: () => void }) {
  const [marcadas, setMarcadas] = useState<string[]>(estado.ias);
  const [vista, setVista] = useState(estado.ias[0] ?? "claude");
  const [fase, setFase] = useState<Fase>({ tipo: "parado" });
  const [prontas, setProntas] = useState<string[]>(estado.iasInstaladas);
  const [logins, setLogins] = useState<{ abertos: string[]; fechados: string[] }>({ abertos: [], fechados: [] });

  const internet = useContext(InternetAgora);

  const instalando = fase.tipo === "instalando";
  const jaTem = marcadas.filter((ia) => prontas.includes(ia));
  const feito = !instalando && marcadas.length > 0 && jaTem.length === marcadas.length;

  const alternar = (ia: string) => {
    if (instalando) return;
    setVista(ia);
    setFase({ tipo: "parado" });
    setMarcadas((m) => IAS.map((x) => x.id).filter((x) => (x === ia ? !m.includes(x) : m.includes(x))));
  };

  const abrirLogin = async (ia: string) => {
    const abriu = await ponte.iaAbrirWeb(ia).then(() => true, () => false);
    setLogins((l) => ({ abertos: [...l.abertos.filter((x) => x !== ia), ...(abriu ? [ia] : [])], fechados: [...l.fechados.filter((x) => x !== ia), ...(abriu ? [] : [ia])] }));
  };

  /** Uma por vez. A que já está pronta não se instala de novo, nem depois de uma falha, nem ao reabrir. */
  const instalar = async () => {
    setFase({ tipo: "instalando", ia: marcadas.find((x) => !prontas.includes(x))!, n: marcadas.findIndex((x) => !prontas.includes(x)) + 1, total: marcadas.length });
    await ponte.iaEscolher(marcadas);
    for (const [i, ia] of marcadas.entries()) {
      if (prontas.includes(ia)) continue;
      setVista(ia);
      setFase({ tipo: "instalando", ia, n: i + 1, total: marcadas.length });
      try {
        await ponte.iaInstalar(ia);
      } catch (e) {
        setFase({ tipo: "erro", erro: e as ErroVisao });
        return;
      }
      setProntas((p) => [...p, ia]);
      await abrirLogin(ia);
    }
    setFase({ tipo: "parado" });
  };

  useNaVolta(fase.tipo === "erro" && fase.erro.tipo === "sem-internet", () => void instalar());

  const oQueHouve = () => {
    if (fase.tipo === "instalando") {
      const nome = NOME_IA[fase.ia];
      return <Estado tom="alerta" andando>{fase.total > 1 ? `${fase.n} de ${fase.total}: ${nome}. Baixando e instalando.` : `${nome}. Baixando e instalando.`}</Estado>;
    }
    if (fase.tipo === "erro") return <Estado tom="erro">{comVolta(fase.erro, internet)}{jaTem.length ? ` Já pronto: ${nomes(jaTem)}.` : ""}</Estado>;
    if (feito) {
      const semLogin = logins.fechados.filter((x) => marcadas.includes(x));
      if (semLogin.length) return <Estado tom="alerta">{`Instalado, mas o login não abriu no navegador: ${nomes(semLogin)}.`}</Estado>;
      const abertos = marcadas.filter((x) => logins.abertos.includes(x));
      if (abertos.length) return <Estado tom="ok">{`Feito. Entre com a sua conta no navegador que abriu: ${nomes(abertos)}.`}</Estado>;
      return <Estado tom="ok">{`Já está neste computador: ${nomes(marcadas)}.`}</Estado>;
    }
    if (!marcadas.length) return <Estado>Marque a que você já assina. Pode ser mais de uma.</Estado>;
    const faltam = marcadas.filter((x) => !prontas.includes(x));
    return <Estado>{faltam.length === 1 ? `O botão instala o ${nomes(faltam)} e abre o login no navegador.` : `O botão instala uma por vez (${nomes(faltam)}) e abre o login de cada uma.`}</Estado>;
  };

  return (
    <Passo
      etiqueta="Passo 2 de 3"
      titulo="Qual IA você já assina?"
      palavra="assina"
      para="Ela escreve, revisa e organiza com você, dentro das suas notas. Cada pessoa usa a própria assinatura."
      lado={<FichaAoLado id={vista} />}
      estado={oQueHouve()}
      acoes={
        <>
          {feito ? (
            <Botao variante="primario" onClick={async () => { await ponte.iaConcluir(marcadas); aoTerminar(); }}>Continuar</Botao>
          ) : (
            <Botao variante="primario" desligado={instalando ? "Instalando." : marcadas.length ? undefined : "Marque pelo menos uma IA."} onClick={() => void instalar()}>
              {fase.tipo === "erro" ? "Tentar de novo" : "Instalar e entrar"}
            </Botao>
          )}
          {feito ? (
            <Botao onClick={() => marcadas.forEach((ia) => void abrirLogin(ia))}>Abrir o login de novo</Botao>
          ) : (
            <Botao desligado={instalando ? "Instalando." : undefined} onClick={async () => { await ponte.iaConcluir([]); aoTerminar(); }}>Ainda não tenho IA</Botao>
          )}
        </>
      }
    >
      <div className="grid-3">
        {IAS.map(({ id, nome, quem }) => (
          <button key={id} type="button" className="cartao ia-cartao" aria-pressed={marcadas.includes(id)} aria-disabled={instalando || undefined} onClick={() => alternar(id)}>
            <Marca ligada={marcadas.includes(id)} />
            <b>{nome}</b>
            <span>{quem}</span>
            <span className="ia-pronta">{prontas.includes(id) ? "Instalada" : ""}</span>
          </button>
        ))}
      </div>
    </Passo>
  );
}
