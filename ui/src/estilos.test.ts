import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { propriedadesProibidasEmEstados } from "./test-utils/estados";

const aqui = import.meta.dirname;
const apps = ["preparar", "comecar", "ajuda", "voz", "ajustes", "nuvem"].map((a) => join(aqui, `../../apps/${a}/src/estilo.css`));
const pecas = readdirSync(aqui).filter((f) => f.endsWith(".css")).map((f) => join(aqui, f));

describe("folhas de estilo das telas da casa", () => {
  it.each([...pecas, ...apps].map((p) => [p.split("/").slice(-3).join("/"), p]))("%s: estado só muda cor, fundo, contorno e sombra", (_, caminho) => {
    expect(propriedadesProibidasEmEstados(readFileSync(caminho, "utf8"))).toEqual([]);
  });

  it.each(apps.map((p) => [p.split("/").slice(-3).join("/"), p]))("%s: cor e letra vêm do ui, e o peso é um só", (_, caminho) => {
    const css = readFileSync(caminho, "utf8").replace(/mask-image:[^;]+;/g, "");
    expect(css.match(/#[0-9a-f]{3,8}\b|rgba?\(/gi) ?? []).toEqual([]);
    expect(css.match(/(font|font-weight): *[5-9]00/g) ?? []).toEqual([]);
    expect(css).not.toMatch(/font(-family)?:[^;]*(Inter|JetBrains|Helonik)/);
  });
});
