import { useEffect, useState } from "react";
import { Botao, Titulo } from "@novasce/ui";
import { api, frase, type PlacaDeVideo } from "../api";
import { NOME_DO_PAPEL, type Papel } from "../estado";

export function textoDaPlaca(placa: PlacaDeVideo | null): { texto: string; tom: "ok" | "alerta" | "neutro" } {
  if (!placa) return { texto: "Procurando a placa de vídeo.", tom: "neutro" };
  const { nvidia, nvidiaAntiga, varianteDaImagem } = placa;
  if (nvidia && nvidiaAntiga) {
    return varianteDaImagem === "padrao"
      ? {
          texto: `Placa de vídeo encontrada: ${nvidia}. Ela é antiga para o driver da NVIDIA, então esta máquina usa a versão padrão.`,
          tom: "ok",
        }
      : {
          texto: `Placa de vídeo encontrada: ${nvidia}. Ela é antiga para o driver da NVIDIA: troque para a versão padrão antes de usar.`,
          tom: "alerta",
        };
  }
  if (nvidia && varianteDaImagem === "nvidia") {
    return { texto: `Placa de vídeo encontrada: ${nvidia}. Esta máquina usa a versão com NVIDIA.`, tom: "ok" };
  }
  if (!nvidia && varianteDaImagem === "padrao") {
    return { texto: "Nenhuma placa NVIDIA encontrada. Esta máquina usa a versão padrão.", tom: "ok" };
  }
  if (nvidia) {
    return {
      texto: `Placa de vídeo encontrada: ${nvidia}, mas esta máquina está na versão padrão. Troque para a versão com NVIDIA antes de usar.`,
      tom: "alerta",
    };
  }
  return {
    texto: "Nenhuma placa NVIDIA encontrada, mas esta máquina está na versão com NVIDIA. Troque para a versão padrão antes de usar.",
    tom: "alerta",
  };
}

const CARTOES: { papel: Papel; texto: string }[] = [
  { papel: "notebook", texto: "Login normal." },
  { papel: "autonoma", texto: "Fica ligada. Não precisa de tela nem de TV." },
  { papel: "sede", texto: "Liga direto na Sala." },
];

/** `atual`: o papel que a máquina já tem. A pergunta volta com ele marcado. */
export function PassoPapel({ atual, aoDefinir }: { atual: Papel | null; aoDefinir: (papel: Papel, nome: string) => void }) {
  const [placa, setPlaca] = useState<PlacaDeVideo | null>(null);
  const [escolha, setEscolha] = useState<Papel | null>(atual);
  const [ocupado, setOcupado] = useState(false);
  const [erro, setErro] = useState("");

  useEffect(() => {
    api.placaDeVideo().then(setPlaca).catch(() => setPlaca({ nvidia: null, nvidiaAntiga: false, varianteDaImagem: "padrao" }));
  }, []);

  async function continuar() {
    if (!escolha) return;
    setOcupado(true);
    setErro("");
    try {
      aoDefinir(escolha, await api.definirPapel(escolha));
    } catch (e) {
      setErro(frase(e));
    } finally {
      setOcupado(false);
    }
  }

  const linha = textoDaPlaca(placa);
  return (
    <section className="passo">
      <Titulo tamanho="grande">Para que ela serve?</Titulo>
      <p className="texto">Isso muda o que liga sozinho. Dá para trocar depois.</p>
      <div className="cartoes" role="radiogroup" aria-label="Para que ela serve">
        {CARTOES.map((cartao) => (
          <button
            key={cartao.papel}
            type="button"
            role="radio"
            aria-checked={escolha === cartao.papel}
            aria-label={NOME_DO_PAPEL[cartao.papel]}
            className="cartao-papel"
            onClick={() => setEscolha(cartao.papel)}
          >
            <b>{NOME_DO_PAPEL[cartao.papel]}</b>
            <span>{cartao.texto}</span>
          </button>
        ))}
      </div>
      <p className={`linha-estado linha-estado--${linha.tom}`}>
        <span className="ponto" aria-hidden="true" />
        {linha.texto}
      </p>
      <p className="aviso-erro" role="alert">{erro}</p>
      <div className="acoes">
        <Botao variante="primario" disabled={!escolha || ocupado} onClick={() => void continuar()}>
          Continuar
        </Botao>
      </div>
    </section>
  );
}
