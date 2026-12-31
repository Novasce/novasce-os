import { Catavento, Frequencia } from "@novasce/ui";
import type { EstadoTela, Tela } from "./tipos";

const PASSOS: { nome: string; telas: Tela[] }[] = [
  { nome: "Tenancy", telas: ["passo1"] },
  { nome: "IA", telas: ["passo2"] },
  { nome: "Brain", telas: ["passo3", "espacos"] },
];

/** As três marcas do alto: a do passo de agora acesa, as feitas cheias. `tela` é a que está à vista. */
export function Nav({ estado, tela }: { estado: EstadoTela; tela: Tela }) {
  const semIa = estado.passosFeitos >= 2 && estado.ias.length === 0;
  return (
    <header className="topo">
      <Catavento tamanho={26} cor="var(--teal)" />
      <ol className="marcas" aria-label="Passos do Começar">
        {PASSOS.map((p, n) => {
          const agora = p.telas.includes(tela);
          const depois = p.nome === "IA" && semIa;
          const feito = !agora && !depois && n < estado.passosFeitos;
          return (
            <li key={p.nome} className={agora ? "agora" : feito ? "feito" : "falta"} aria-current={agora ? "step" : undefined}>
              <i aria-hidden="true">{feito ? "✓" : n + 1}</i>
              {p.nome}
              <span className="so-leitor">{agora ? ", passo de agora" : feito ? ", feito" : depois ? ", ficou para depois" : ", falta"}</span>
            </li>
          );
        })}
      </ol>
      <Frequencia className="topo-onda" acorda={tela} />
    </header>
  );
}
