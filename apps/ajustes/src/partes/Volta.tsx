import { Botao } from "@novasce/ui";
import { useEffect, useState } from "react";
import type { Pedido } from "../leitura";
import * as ponte from "../ponte";
import type { Volta } from "../tipos";

type Props = { volta: Volta; pedido: Pedido };

/** O que está aberto agora, lido de novo enquanto a pessoa decide. `null`: ainda não veio. */
function useAberto(olhando: boolean): string[] | null {
  const [aberto, setAberto] = useState<string[] | null>(null);
  useEffect(() => {
    setAberto(null);
    if (!olhando) return undefined;
    let vale = true;
    const ler = () =>
      ponte
        .versaoAberto()
        .then((l) => vale && setAberto(l))
        .catch(() => vale && setAberto(["Não deu para ver o que está aberto. Espere um instante."]));
    void ler();
    const relogio = setInterval(() => void ler(), 3000);
    return () => {
      vale = false;
      clearInterval(relogio);
    };
  }, [olhando]);
  return aberto;
}

/** A outra versão guardada, com a troca em dois toques. O lugar é sempre o mesmo: só o texto e os botões mudam. */
export function OutraVersao({ volta, pedido }: Props) {
  const [confirma, setConfirma] = useState(false);
  const nova = volta.situacao === "nova";
  const decidindo = volta.administra && volta.situacao !== "nenhuma" && (confirma || volta.pedida);
  const aberto = useAberto(decidindo);
  const trocando = pedido.fazendo === "trocar";
  const ocupado = pedido.fazendo ? "Um pedido já está a caminho" : undefined;

  const trocar = async () => {
    await pedido.fazer("trocar", async () => {
      await ponte.versaoTrocar(nova ? "ir" : "voltar");
      return "Fechando tudo para reiniciar.";
    });
    setConfirma(false);
  };
  const deixar = async () => {
    setConfirma(false);
    if (volta.pedida)
      await pedido.fazer("deixar", async () => {
        await ponte.versaoDeixar();
        return "Nada muda: a máquina continua na versão de agora.";
      });
  };

  let texto: string;
  if (volta.situacao === "nenhuma") texto = "Nenhuma outra guardada nesta máquina.";
  else if (trocando) texto = "Pedindo à máquina. Se ela perguntar, digite a senha de administrador.";
  else if (decidindo && aberto?.length) texto = "A máquina só reinicia quando isto acabar:";
  else if (volta.pedida) texto = `A troca já está pedida: a ${volta.outra} entra quando a máquina reiniciar.`;
  else if (confirma) texto = nova ? "A máquina reinicia na versão nova. Leva alguns minutos." : "A máquina reinicia na versão de antes. Leva alguns minutos.";
  else if (nova) texto = `${volta.outra}, guardada nesta máquina. ${daNova(volta)}`;
  else texto = `${volta.outra}, guardada nesta máquina. Os seus arquivos não mudam.`;

  const impede = aberto === null ? "Conferindo o que está aberto" : aberto[0];
  return (
    <div className="linha outra">
      <dt>{nova ? "A versão nova" : "A versão de antes"}</dt>
      <dd>
        <p>{texto}</p>
        {volta.situacao === "antes" && !volta.administra ? <p className="junto">Só quem administra a máquina vê o botão Voltar.</p> : null}
        {volta.contas && !decidindo ? <p className="junto">{volta.contas}</p> : null}
        {decidindo && !trocando ? (
          aberto?.length ? (
            <ul className="junto alerta" role="status">{aberto.map((a) => <li key={a}>{a}</li>)}</ul>
          ) : (
            <ul className="junto">{[volta.contas, ...volta.avisos].filter((a) => a !== null).map((a) => <li key={a}>{a}</li>)}</ul>
          )
        ) : null}
      </dd>
      {volta.administra && volta.situacao !== "nenhuma" ? (
        <div className="escolhas">
          {decidindo ? (
            // O "Deixar como está" cai no lugar do primeiro toque: dois toques sem querer não reiniciam.
            <>
              <Botao autoFocus={confirma} desligado={ocupado} onClick={() => void deixar()}>Deixar como está</Botao>
              <Botao variante="primario" desligado={ocupado ?? impede} onClick={() => void trocar()}>{nova ? "Ir e reiniciar" : "Voltar e reiniciar"}</Botao>
            </>
          ) : (
            <Botao desligado={ocupado} onClick={() => { pedido.limpar(); setConfirma(true); }}>{nova ? "Ir para a nova" : "Voltar"}</Botao>
          )}
        </div>
      ) : null}
    </div>
  );
}

function daNova(v: Volta): string {
  if (v.segurada === null) return "A busca automática pode trazê-la de volta.";
  return v.prazo ? "No 14º dia, a busca por versão nova volta sozinha." : "A nova não volta sozinha. Quem administra decide quando.";
}

const haQuanto = (d: number) => (d === 0 ? "Desde hoje" : d === 1 ? "Há 1 dia" : `Há ${d} dias`);

function custo(v: Volta): string {
  if (!v.administra) return "Quem administra a máquina decide quando ela volta a buscar.";
  // A versão que a busca traz nasce desta, e a outra sai.
  if (v.contas) return "Voltar a buscar traz a mais nova de todas, com as contas e as senhas daqui.";
  return "Voltar a buscar traz a mais nova de todas, que pode já vir consertada.";
}

/** No lugar da versão pronta, enquanto a busca está segurada. */
export function BuscaSegurada({ volta, pedido }: Props) {
  const soltar = () =>
    void pedido.fazer("soltar", async () => {
      await ponte.versaoSoltar();
      return "A busca voltou: a mais nova chega no próximo domingo e espera você mandar.";
    });
  return (
    <>
      <span className="etq">Busca segurada</span>
      <span className="nome-grande">{haQuanto(volta.segurada ?? 0)}</span>
      <p className={volta.lembrar ? "muda alerta" : "muda"}>
        {volta.lembrar
          ? "O sistema está há muito tempo sem atualização de segurança."
          : "O sistema fica nesta versão. Os aplicativos seguem se atualizando."}
      </p>
      <p className="custo">{custo(volta)}</p>
      {volta.administra ? (
        <div className="botoes">
          <Botao desligado={pedido.fazendo ? "Um pedido já está a caminho" : undefined} onClick={soltar}>Voltar a buscar</Botao>
        </div>
      ) : null}
    </>
  );
}
