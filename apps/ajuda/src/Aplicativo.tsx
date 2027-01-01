import type { Recomendado } from "@novasce/ajuda";
import { Botao } from "@novasce/ui";
import type { ReactNode } from "react";
import type { UsoDaLoja } from "./useLoja";

type Fala = { tom?: "ok" | "erro"; texto: string };

/** A frase da linha: para que serve, ou o que aconteceu e a saída. */
export function fala({ nome, flatpak }: Recomendado, { rede, como, toques }: UsoDaLoja): Fala | null {
  const a = como(flatpak);
  const toque = toques[flatpak];
  if (a?.estado === "instalando") return { texto: "Pode fechar esta janela: a instalação continua." };
  if (toque === "nao-abriu") return { tom: "erro", texto: a?.estado === "instalado" ? `O ${nome} não abriu. Toque em Abrir de novo ou peça ajuda.` : `O ${nome} não está mais neste computador. Toque em Instalar.` };
  if (a?.estado === "instalado") {
    if (toque === "abrindo") return { tom: "ok", texto: `Abrindo o ${nome}.` };
    return toque === "pediu" ? { tom: "ok", texto: "Instalado, só na sua conta." } : null;
  }
  if (a?.motivo === "espaco") return { tom: "erro", texto: `Falta espaço para o ${nome}. Apague o que não usa e toque em Instalar de novo.` };
  if (a?.motivo === "rede") return { tom: "erro", texto: `A internet caiu antes de o ${nome} chegar. ${rede ? "Toque em Instalar de novo." : "Toque em Instalar quando ela voltar."}` };
  if (a?.motivo === "outro" || toque === "nao-pediu") return { tom: "erro", texto: `O ${nome} não foi instalado. Toque em Instalar de novo ou peça ajuda.` };
  return null;
}

/** Uma linha da casa: o nome, a frase e um botão, sempre no mesmo lugar. */
export function Linha({ nome, frase, botao }: { nome: ReactNode; frase: ReactNode; botao: ReactNode }) {
  return (
    <li className="aplicativo">
      <b>{nome}</b>
      {frase}
      {botao}
    </li>
  );
}

export function Aplicativo({ app, uso, nome, explica = app.descricao }: { app: Recomendado; uso: UsoDaLoja; nome?: ReactNode; explica?: string }) {
  const a = uso.como(app.flatpak);
  const f = fala(app, uso);
  const [palavra, desligado] =
    a?.estado === "instalado" ? ["Abrir"]
    : a?.estado === "instalando" ? ["Instalando", "Instalando."]
    : !uso.rede ? ["Sem internet", "Dá para instalar quando a internet voltar."]
    : ["Instalar", a ? undefined : "Conferindo o que já está neste computador."];
  return (
    <Linha
      nome={nome ?? app.nome}
      frase={<span role="status" className={`frase ${f?.tom ?? ""}`}>{f?.texto ?? explica}</span>}
      botao={
        <Botao tamanho="pequeno" variante={palavra === "Instalar" && a ? "primario" : "secundario"} desligado={desligado} aria-label={`${palavra}: ${app.nome}`} onClick={() => void (palavra === "Abrir" ? uso.abrir : uso.instalar)(app.flatpak)}>
          {palavra}
        </Botao>
      }
    />
  );
}
