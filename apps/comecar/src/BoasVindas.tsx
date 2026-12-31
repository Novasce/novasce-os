import { Botao, Catavento, Frequencia, Titulo } from "@novasce/ui";
import * as ponte from "./ponte";
import type { EstadoTela } from "./tipos";

export function prazoCurto(iso: string, agora = new Date()): string {
  const d = new Date(iso);
  const dias = (d.getTime() - agora.getTime()) / 86_400_000;
  if (dias >= 0 && dias < 7) return new Intl.DateTimeFormat("pt-BR", { weekday: "long", timeZone: "America/Sao_Paulo" }).format(d).replace("-feira", "");
  return new Intl.DateTimeFormat("pt-BR", { day: "2-digit", month: "2-digit", timeZone: "America/Sao_Paulo" }).format(d);
}

type Cartao = { titulo: string; texto: string; botao?: string; acao?: () => void };

/** O que falta do Tenancy some e vira uma frase: nada de cartão vazio nem de botão que não abre. */
export function oQueFaltaDizer(estado: EstadoTela): string {
  const { area, primeiraTarefa } = estado.boasVindas!;
  if (area && primeiraTarefa) return "";
  if (estado.antesDoPasso1) return "A sua área e a sua primeira tarefa aparecem depois que você entrar no Tenancy, se já estiverem lá.";
  if (!area && !primeiraTarefa) return "A sua área e a sua primeira tarefa ainda não estão no Tenancy.";
  return area ? "A sua primeira tarefa ainda não está no Tenancy." : "A sua área ainda não está no Tenancy.";
}

export function BoasVindasTela({ estado, aoTerminar }: { estado: EstadoTela; aoTerminar: () => void }) {
  const b = estado.boasVindas!;
  const abrir = (url: string) => (url ? () => void ponte.abrirUrl(url) : undefined);
  const cartoes: Cartao[] = [
    { titulo: "A casa", texto: "O Manual da Novasce: como a gente trabalha, as áreas e quem cuida de cada uma.", botao: "Ler o manual", acao: () => void ponte.abrirTenancy("/time/material") },
  ];
  if (b.area) cartoes.push({ titulo: `A sua área: ${b.area.nome}`, texto: b.area.dono ? `Quem cuida: ${b.area.dono}.` : "O documento da área.", botao: "Abrir a área", acao: abrir(b.area.url) });
  if (b.primeiraTarefa)
    cartoes.push({
      titulo: "A sua primeira tarefa",
      texto: `${b.primeiraTarefa.titulo.charAt(0).toUpperCase()}${b.primeiraTarefa.titulo.slice(1)}${b.primeiraTarefa.prazo ? `, prazo ${prazoCurto(b.primeiraTarefa.prazo)}` : ""}.`,
      botao: "Abrir a tarefa",
      acao: abrir(b.primeiraTarefa.url),
    });
  const falta = oQueFaltaDizer(estado);
  return (
    <div className="boas">
      <div className="boas-lado">
        <Catavento tamanho={72} cor="var(--teal)" />
        <Titulo palavra="chegou">{b.firstName ? `Que bom que você chegou, ${b.firstName}.` : "Que bom que você chegou."}</Titulo>
        <p>{estado.antesDoPasso1 ? "Conheça a casa. Depois, três passos deixam este computador pronto." : "Veja o que é seu na casa. Depois, faltam dois passos."}</p>
        <Frequencia className="boas-onda" />
      </div>
      <section className="boas-corpo">
        {cartoes.map((c, n) => (
          <div key={c.titulo} className="cartao cartao-linha">
            <span className="num">{n + 1}</span>
            <div className="cartao-texto"><b>{c.titulo}</b><br />{c.texto}</div>
            {c.acao ? <Botao onClick={c.acao}>{c.botao}</Botao> : null}
          </div>
        ))}
        {falta ? <p className="solto">{falta}</p> : null}
        <div className="acoes">
          <Botao variante="primario" onClick={async () => { await ponte.boasVindasVista(); aoTerminar(); }}>Vamos para os passos</Botao>
          <span className="etq">Dá para ler isto depois: o manual fica no Tenancy.</span>
        </div>
      </section>
    </div>
  );
}
