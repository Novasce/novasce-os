import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { cores, movimento } from "./tokens";

const css = readFileSync(join(import.meta.dirname, "tokens.css"), "utf8");
const valor = (nome: string) => css.match(new RegExp(`--nv-${nome}: (#[0-9A-F]{6})`))?.[1] ?? "";

const luz = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contraste = (a: string, b: string) => {
  const [claro, escuro] = [luz(a), luz(b)].sort((x, y) => y - x);
  return (claro + 0.05) / (escuro + 0.05);
};

describe("tokens da marca", () => {
  it("as quatro cores do manual de dezembro de 2026", () => {
    expect([cores.branco, cores.verde, cores.preto, cores.chumbo]).toEqual(["#FFFFFF", "#00666C", "#060808", "#3A4245"]);
  });

  it("cada cor do tokens.ts existe no tokens.css", () => {
    for (const cor of Object.values(cores)) expect(css.toUpperCase()).toContain(cor.toUpperCase());
  });

  it("não tem versão escura e nenhuma letra sem licença", () => {
    expect(css).not.toMatch(/data-tema|prefers-color-scheme/);
    expect(css).not.toMatch(/helonik/i);
  });

  it("o movimento: uma curva, 160, 200 e 240 ms", () => {
    expect(movimento).toEqual({ curva: "cubic-bezier(.2, .7, .2, 1)", trocaMs: 160, entraMs: 200, passoMs: 240 });
    expect(css).toContain("--nv-curva: cubic-bezier(.2, .7, .2, 1)");
  });

  it("menos movimento zera as durações e deixa a cor", () => {
    expect(css).toContain("prefers-reduced-motion: reduce");
    expect(css).toMatch(/--nv-troca: 0ms/);
  });
});

describe("contraste medido", () => {
  it.each([
    ["tinta", "papel"], ["tinta", "teal-suave"], ["tinta", "teal-escolha"], ["tinta-2", "papel"], ["tinta-2", "teal-suave"], ["tinta-2", "teal-escolha"],
    ["apagado", "papel"], ["desligado", "papel"], ["teal", "papel"], ["teal", "teal-suave"], ["teal-escuro", "teal-escolha"],
    ["sobre-teal", "teal"], ["sobre-teal", "teal-escuro"], ["ok", "papel"], ["alerta", "papel"], ["erro", "papel"],
  ])("texto %s em %s: 4,5 para 1", (frente, fundo) => {
    expect(contraste(valor(frente), valor(fundo))).toBeGreaterThanOrEqual(4.5);
  });

  it.each([
    ["linha-2", "papel"], ["linha-2", "teal-suave"], ["linha-2", "teal-escolha"], ["teal", "papel"], ["teal", "teal-escolha"], ["erro", "papel"], ["alerta", "papel"],
  ])("foco, borda e ponto %s em %s: 3 para 1", (frente, fundo) => {
    expect(contraste(valor(frente), valor(fundo))).toBeGreaterThanOrEqual(3);
  });
});
