import { describe, expect, it } from "vitest";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { textoDaPlaca } from "./passos/PassoPapel";
import { aoReiniciar } from "./passos/PassoPronto";
import { lerRegistro } from "./passos/PassoRegistro";

describe("textos das telas", () => {
  it("a placa NVIDIA na versão com NVIDIA, como no canvas", () => {
    expect(textoDaPlaca({ nvidia: "NVIDIA GeForce RTX 2060", nvidiaAntiga: false, varianteDaImagem: "nvidia" })).toEqual({
      texto: "Placa de vídeo encontrada: NVIDIA GeForce RTX 2060. Esta máquina usa a versão com NVIDIA.",
      tom: "ok",
    });
  });

  it("sem NVIDIA na versão padrão", () => {
    expect(textoDaPlaca({ nvidia: null, nvidiaAntiga: false, varianteDaImagem: "padrao" }).tom).toBe("ok");
  });

  it("versão errada para a placa vira alerta", () => {
    expect(textoDaPlaca({ nvidia: "NVIDIA GeForce RTX 2060", nvidiaAntiga: false, varianteDaImagem: "padrao" }).tom).toBe("alerta");
    expect(textoDaPlaca({ nvidia: null, nvidiaAntiga: false, varianteDaImagem: "nvidia" }).tom).toBe("alerta");
  });

  it("NVIDIA antiga (Kepler do iMac de 2012) fica na versão padrão", () => {
    expect(textoDaPlaca({ nvidia: "NVIDIA GeForce GT 640M", nvidiaAntiga: true, varianteDaImagem: "padrao" })).toEqual({
      texto: "Placa de vídeo encontrada: NVIDIA GeForce GT 640M. Ela é antiga para o driver da NVIDIA, então esta máquina usa a versão padrão.",
      tom: "ok",
    });
    expect(textoDaPlaca({ nvidia: "NVIDIA GeForce GT 640M", nvidiaAntiga: true, varianteDaImagem: "nvidia" }).tom).toBe("alerta");
  });

  it("enquanto procura a placa, diz isso", () => {
    expect(textoDaPlaca(null)).toEqual({ texto: "Procurando a placa de vídeo.", tom: "neutro" });
  });

  it("o código na tela diz que continua sozinho, e o trocado diz que o de antes venceu", () => {
    expect(lerRegistro({ tipo: "esperando", codigo: "R7M2PX", trocou: false })).toMatchObject({ codigo: "R7M 2PX", linha: "Esperando a aprovação. Continua sozinho." });
    expect(lerRegistro({ tipo: "parado", trocou: true }).linha).toBe("O código venceu. Pedindo outro.");
    expect(lerRegistro({ tipo: "esperando", codigo: "K4T9WB", trocou: true }).linha).toContain("O código de antes venceu, e este é o novo.");
    expect(lerRegistro({ tipo: "aprovado" }).linha).toBe("Aprovada.");
  });

  it("recusado e vencido sem ninguém dizem o que houve e deixam pedir outro", () => {
    expect(lerRegistro({ tipo: "negado" })).toMatchObject({ linha: "Quem administra recusou este código. Peça outro para tentar de novo.", acoes: ["outro-codigo"] });
    expect(lerRegistro({ tipo: "expirado" }).acoes).toEqual(["outro-codigo"]);
  });

  it("sem internet ou sem o Tenancy, há sempre uma saída", () => {
    expect(lerRegistro({ tipo: "sem-internet" }).acoes).toEqual(["tentar", "rede"]);
    expect(lerRegistro({ tipo: "erro", mensagem: "x" }).acoes).toContain("rede");
    expect(lerRegistro({ tipo: "sem-modulo" }).acoes).toEqual(["depois", "tentar"]);
  });

  it("a que trabalha sozinha explica o monitor e o que fazer se ela sumir", () => {
    const linhas = aoReiniciar("autonoma", "novasce-autonoma-3f2a").join(" ");
    expect(linhas).toContain("o monitor pode sair");
    expect(linhas).toContain("ela aparece como novasce-autonoma-3f2a. Se ela sumir de lá");
    expect(aoReiniciar("sede", "x").join(" ")).toContain("Sala");
  });

  it("nenhum texto de tela tem travessão nem ponto do meio", () => {
    const pasta = join(import.meta.dirname, ".");
    const arquivos = (readdirSync(pasta, { recursive: true }) as string[]).filter((f) => /\.tsx?$/.test(f) && !f.includes(".test."));
    expect(arquivos.length).toBeGreaterThan(8);
    for (const f of arquivos) expect(readFileSync(join(pasta, f), "utf8"), f).not.toMatch(/[\u2014\u00b7]/);
  });
});
