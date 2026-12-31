import { Botao, Campo } from "@novasce/ui";
import { useEffect, useRef, useState } from "react";
import * as ponte from "./ponte";
import { FichaAoLado, Passo } from "./Passo";
import type { ErroVisao, EstadoTela } from "./tipos";

/** A chave pessoal mora em IA › Novasce AI Tools, aba Chaves (o /config/ia é o gasto da Casa, só do administrador). */
export const CAMINHO_DA_CHAVE = "/ia?tab=chaves";

type Estado = { tom: "" | "ok" | "erro" | "alerta"; texto: string };
const NADA: Estado = { tom: "", texto: "" };
type Props = { estado: EstadoTela; atualizar: () => Promise<unknown>; escolherIa: () => void };

type Opcao = { id: string; nome: string; texto: string; estado: Estado; desligado?: string; ligar: () => void; link: string };

export function Fim({ estado, atualizar, escolherIa }: Props) {
  const visto = useRef(false);
  const [manha, setManha] = useState(estado.manha);
  const [vista, setVista] = useState("drive");
  const [houve, setHouve] = useState<Record<string, Estado>>({});
  const [chave, setChave] = useState("");
  const [ligando, setLigando] = useState(false);
  const diz = (id: string, tom: Estado["tom"], texto: string) => setHouve((h) => ({ ...h, [id]: { tom, texto } }));

  useEffect(() => {
    if (!visto.current) {
      visto.current = true;
      void ponte.fimVisto();
    }
  }, []);

  const tentar = async (id: string, acao: () => Promise<void>, antes: string, depois: Estado) => {
    diz(id, "alerta", antes);
    try {
      await acao();
      diz(id, depois.tom, depois.texto);
      await atualizar();
      return true;
    } catch (e) {
      diz(id, "erro", (e as ErroVisao).mensagem);
      return false;
    }
  };

  const ligarClaude = async () => {
    setLigando(true);
    const foi = await tentar("ia", () => ponte.iaLigarTenancy("claude", chave.trim()), "Ligando.", { tom: "ok", texto: "Ligado. O Claude já enxerga o seu Tenancy." });
    if (foi) setChave("");
    setLigando(false);
  };

  const temClaude = estado.iasInstaladas.includes("claude");
  const opcoes: Opcao[] = [
    {
      id: "drive", nome: "Documentos na nuvem", link: "Ficha",
      texto: "A pasta Documentos fica salva no seu Google Drive.",
      estado: estado.googleConectado ? { tom: "ok", texto: "Ligado." } : houve.drive ?? NADA,
      desligado: estado.googleConectado ? "Já está ligado." : houve.drive?.tom === "alerta" ? "Esperando o Google." : undefined,
      ligar: () => void tentar("drive", ponte.googleConectar, "Esperando você entrar no Google, no navegador.", { tom: "ok", texto: "Ligado." }),
    },
    {
      id: "bitwarden", nome: "As suas senhas", link: "Ficha",
      texto: "As suas no Bitwarden, de graça. As do time ficam no Cofre do Tenancy.",
      estado: houve.bitwarden ?? NADA,
      ligar: () => void tentar("bitwarden", ponte.abrirBitwarden, "Abrindo o Bitwarden.", { tom: "ok", texto: "O Bitwarden abriu. Crie a sua conta nele." }),
    },
    {
      id: "voz", nome: "Falar em vez de digitar", link: "Ficha",
      texto: estado.vozQualquerCampo ? "Segure Super + Espaço e fale. Funciona sem internet." : "Use o botão Falar nos apps da casa. Funciona sem internet.",
      estado: houve.voz ?? NADA,
      ligar: () => void tentar("voz", ponte.vozTestar, "Abrindo.", { tom: "ok", texto: "Pode testar: fale na janela que abriu." }),
    },
    {
      id: "ia", nome: "A IA dentro do Tenancy", link: estado.claudeLigado ? "Trocar a chave" : "Como funciona",
      texto: "Ela passa a ver as suas tarefas e o seu dia. Por enquanto, só o Claude.",
      estado: houve.ia ?? (estado.claudeLigado ? { tom: "ok", texto: "Ligado." } : NADA),
      desligado: estado.claudeLigado ? "Já está ligado." : undefined,
      ligar: () => { if (temClaude) setVista("ia"); else escolherIa(); },
    },
  ];

  const d = estado.descobertas;
  const descobertas: [boolean, string][] = [[d.falou, "Falou pela primeira vez"], [d.pediuAjuda, "Pediu ajuda uma vez"], [d.achouNota, "Achou uma nota pela busca"], [d.trocouAtalho, "Trocou o atalho de falar"]];

  const painelDaIa = (
    <aside className="lado" aria-label="Ligar o Claude ao Tenancy">
      <div className="lado-ia">
        <b>Ligar o Claude ao Tenancy</b>
        <span>O Claude deste computador passa a ver o seu quadro, com o seu acesso e nada além dele.</span>
        <span>1. Crie a sua chave no Tenancy.</span>
        <button type="button" className="link" onClick={() => void ponte.abrirTenancy(CAMINHO_DA_CHAVE)}>Criar a chave no Tenancy</button>
        <span>2. Cole aqui. Ela fica só na sua conta deste computador.</span>
        <Campo rotulo="Chave de IA do Tenancy" type="password" autoComplete="off" value={chave} onChange={(e) => setChave(e.target.value)} placeholder="cole a chave" />
        <Botao desligado={!temClaude ? "Instale o Claude primeiro." : ligando ? "Ligando." : chave.trim() ? undefined : "Cole a chave primeiro."} onClick={() => void ligarClaude()}>Ligar o Claude</Botao>
        {temClaude ? null : <button type="button" className="link" onClick={escolherIa}>Instalar o Claude</button>}
      </div>
    </aside>
  );

  return (
    <Passo
      titulo="Pronto. É sua."
      palavra="sua"
      para="O computador já funciona. O que está aqui é opcional, e dá para ligar outro dia."
      lado={vista === "ia" ? painelDaIa : <FichaAoLado id={vista} />}
      acoes={<Botao variante="primario" onClick={() => void ponte.fechar()}>Abrir a mesa</Botao>}
    >
      <div className="opcoes">
        {opcoes.map((o) => (
          <div key={o.id} className="opcao">
            <div className="opcao-texto">
              <b>{o.nome}</b>
              <span className={`opcao-estado ${o.estado.tom}`} role="status">{o.estado.texto || o.texto}</span>
            </div>
            <button type="button" className="link" aria-pressed={vista === o.id} aria-label={`${o.link}: ${o.nome}`} onClick={() => setVista(o.id)}>{o.link}</button>
            <Botao tamanho="pequeno" aria-label={`Ligar: ${o.nome}`} desligado={o.desligado} onClick={o.ligar}>Ligar</Botao>
          </div>
        ))}
      </div>
      <label className="manha">
        <input type="checkbox" checked={manha} onChange={(e) => { setManha(e.target.checked); void ponte.manhaDefinir(e.target.checked); }} />
        Abrir o Meu dia ao chegar de manhã
      </label>
      <div className="descobertas">
        <span className="etq teal">Descobertas</span>
        {descobertas.map(([feito, texto]) => <span key={texto} className={feito ? "sim" : undefined}><i aria-hidden="true">{feito ? "✓" : "○"}</i> {texto}</span>)}
      </div>
    </Passo>
  );
}
