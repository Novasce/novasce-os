import { RECOMENDADOS } from "@novasce/ajuda";
import { Botao, Titulo } from "@novasce/ui";
import { useState } from "react";
import { Aplicativo, Linha } from "./Aplicativo";
import * as ponte from "./ponte";
import { useLoja } from "./useLoja";

const BITWARDEN = RECOMENDADOS.find((r) => r.id === "bitwarden")!;

/** Só a porta: nenhuma senha passa por aqui. Quem guarda, mostra e confere é o Bitwarden e o Cofre do Tenancy. */
export function Senhas({ voltar }: { voltar: () => void }) {
  const uso = useLoja();
  const [cofre, setCofre] = useState<"abrindo" | "nao-abriu" | null>(null);
  const abrirCofre = () => void ponte.abrirUrl("/cofre").then(() => setCofre("abrindo"), () => setCofre("nao-abriu"));
  return (
    <section className="detalhe">
      <Botao tamanho="pequeno" onClick={voltar}>Voltar</Botao>
      <Titulo como="h2">As suas e as do time</Titulo>
      <p className="resumo">Cada senha mora num lugar só. Nenhuma aparece nesta tela.</p>
      <ul className="aplicativos senhas">
        <Aplicativo app={BITWARDEN} uso={uso} nome={<>As suas<small>no Bitwarden</small></>} explica="As que só você usa. O Bitwarden abre com a sua senha mestra, que ninguém da casa tem." />
        <Linha
          nome={<>As do time<small>no Cofre do Tenancy</small></>}
          frase={
            <span role="status" className={`frase ${cofre === "abrindo" ? "ok" : cofre ? "erro" : ""}`}>
              {cofre === "abrindo" ? "Abrindo o Cofre do Tenancy." : cofre ? "O Cofre não abriu. Toque em Abrir de novo ou peça ajuda." : "As da casa, que mais de uma pessoa usa. Cada senha revelada fica registrada no Tenancy."}
            </span>
          }
          botao={<Botao tamanho="pequeno" desligado={uso.rede ? undefined : "O Cofre abre quando a internet voltar."} aria-label={`${uso.rede ? "Abrir" : "Sem internet"}: Cofre do Tenancy`} onClick={abrirCofre}>{uso.rede ? "Abrir" : "Sem internet"}</Botao>}
        />
      </ul>
    </section>
  );
}
