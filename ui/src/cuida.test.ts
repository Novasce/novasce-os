import { expect, it } from "vitest";
import { quemCuidaDela, type Cuida } from "./cuida";

it("diz quem cuida, ou por que não sabe", () => {
  expect(quemCuidaDela(null)).toBe("perguntando ao Tenancy.");
  expect(quemCuidaDela({ tipo: "pessoa", nome: "Ana Exemplo" })).toBe("Ana Exemplo.");
  const outros: Cuida[] = [{ tipo: "ninguem" }, { tipo: "sem-registro" }, { tipo: "sem-rede" }, { tipo: "nao-sei" }];
  const frases = outros.map(quemCuidaDela);
  expect(new Set(frases).size).toBe(4);
  for (const f of frases) expect(f).toMatch(/^[a-zé].*\.$/);
});
