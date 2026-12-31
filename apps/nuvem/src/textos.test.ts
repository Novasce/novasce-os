import { describe, expect, it } from "vitest";
import { diferenca, eMais, quando, viram } from "./textos";
import type { Versao } from "./tipos";

describe("as frases", () => {
  it("a hora: hoje, ontem e antes", () => {
    const d = (dia: number, h: number, m: number) => new Date(2026, 11, dia, h, m).getTime();
    const agora = d(31, 15, 0);
    expect(quando(d(31, 14, 5), agora)).toBe("às 14:05");
    expect(quando(d(30, 23, 59), agora)).toBe("ontem às 23:59");
    expect(quando(d(28, 9, 0), agora)).toBe("em 28/12 às 09:00");
  });

  it("o que muda, o que falta, o que não se lê e o que é igual", () => {
    const v = (x: Partial<Versao>) => ({ linha: null, falta: null, mais: 0, daParaLer: true, ...x }) as Versao;
    expect(diferenca(v({ linha: "a" }))).toEqual({ rotulo: "A linha que muda", linha: "a" });
    expect(diferenca(v({ falta: "b" }))).toEqual({ rotulo: "Nesta falta a linha", linha: "b" });
    expect(diferenca(v({ daParaLer: false })).linha).toBeNull();
    expect(diferenca(v({})).rotulo).toBe("O texto é o mesmo das outras.");
    expect([eMais(0), eMais(1), eMais(3)]).toEqual(["", "e mais 1 linha", "e mais 3 linhas"]);
    expect([viram(3), viram(7)]).toEqual(["As três viram três notas, lado a lado.", "Todas viram 7 notas, lado a lado."]);
  });
});
