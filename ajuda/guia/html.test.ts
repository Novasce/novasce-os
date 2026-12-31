import { describe, expect, it } from "vitest";
import { cores } from "../../ui/src/tokens";
import { gerarHtml, recusarTravessao } from "./html";

describe("Guia do Novasce OS", () => {
  const html = gerarHtml({ versao: "v1", data: "23/10/2026", catavento: "<svg></svg>" });

  it("tem a régua e o exemplo marcado", () => {
    for (const t of ["Guia do Novasce OS", "v1, 23/10/2026, Material do time", "O que fazer", "Onde clicar", "O que deve aparecer", "Exemplo, dados fictícios", "Palavras deste guia", "Neste guia"]) {
      expect(html).toContain(t);
    }
  });

  it("segue a ordem das seções do canvas", () => {
    const ordem = ["Primeiro dia", "A rotina", "Com o Tenancy", "Pedir ajuda", "Segurança", "Problemas comuns", "Por onde começar"].map((t) => html.indexOf(`<h2 id=`, html.indexOf(`>${t}</a>`)));
    expect(ordem.every((n) => n > 0)).toBe(true);
    expect(html.indexOf("Problemas <em>comuns</em></h2>")).toBeGreaterThan(html.indexOf("Primeiro <em>dia</em></h2>"));
  });

  it("problemas comuns em duas colunas e rodapé da casa", () => {
    expect(html).toContain("<th>O que aparece</th><th>O que fazer</th>");
    expect(html).toContain("Algo não bateu? Pedir ajuda, dizendo a seção. Versão publicada não muda: correção vira versão nova.");
  });

  it("marca nova: só as cores das telas, um peso de letra e nenhum ponto do meio", () => {
    const daCasa = new Set(Object.values(cores).map((c) => c.toUpperCase()));
    expect((html.match(/#[0-9a-f]{6}\b/gi) ?? []).filter((c) => !daCasa.has(c.toUpperCase()))).toEqual([]);
    expect(html).not.toMatch(/font-weight:[5-9]00|JetBrains|Helonik/);
    expect(html).not.toContain("\u00b7");
  });

  it("a frequência entra uma vez, some na impressão e sem o programa o guia abre igual", () => {
    expect(html.match(/<canvas>/g)).toHaveLength(1);
    expect(html).toContain("@media print{@page{size:A4;margin:14mm}.onda,nav{display:none}");
    expect(html).not.toContain("<script>");
    expect(gerarHtml({ versao: "v1", data: "x", catavento: "", onda: "a('</script>')" })).toContain("a('<\\/script>')</script>");
  });

  it("tema claro fixo, sem escuro", () => {
    expect(html).not.toContain("prefers-color-scheme: dark");
  });

  it("recusa travessão", () => {
    expect(() => recusarTravessao("a \u2014 b")).toThrow(/travessão/);
    expect(html.includes("\u2014")).toBe(false);
  });
});
