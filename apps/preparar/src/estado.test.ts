import { describe, expect, it } from "vitest";
import { anotacao, estadoDe, formatarCodigo, lateral, reduzir, type Estado, type EventoDoHelper, type Inicio } from "./estado";

export const DO_COMECO: Inicio = { passo: "papel", registro: null, pessoa: null, refazendo: false, papel: null, contas: [], nome: "novasce", conta: null };
const comeco = estadoDe(DO_COMECO);
const naRede: Estado = { ...comeco, passo: "rede", papel: "notebook" };
const noCodigo: Estado = { ...naRede, passo: "registro", rede: "Rede Exemplo" };
const chega = (e: Estado, ...eventos: EventoDoHelper[]) => eventos.reduce((s, evento) => reduzir(s, { tipo: "evento-do-registro", evento }), e);

describe("estado do Preparar", () => {
  it("cada resposta leva à pergunta seguinte", () => {
    const rede = reduzir(comeco, { tipo: "papel-definido", papel: "autonoma", nome: "novasce-autonoma-3f2a" });
    expect(rede).toMatchObject({ passo: "rede", papel: "autonoma", nome: "novasce-autonoma-3f2a" });
    expect(reduzir(rede, { tipo: "rede-pronta", rede: "cabo" })).toMatchObject({ passo: "registro", rede: "cabo" });
  });

  it("a aprovação fica na tela e fica anotada antes de seguir para a pergunta 4", () => {
    const esperando = chega(noCodigo, { evento: "codigo", codigo: "R7M2PX", expiraEm: "x" });
    expect(esperando.registro).toEqual({ tipo: "esperando", codigo: "R7M2PX", trocou: false });
    expect(anotacao(esperando)).toEqual({ passo: "registro", registro: null });
    const aprovada = chega(esperando, { evento: "aprovado", maquina: "m1" });
    expect(anotacao(aprovada)).toEqual({ passo: "registro", registro: "aprovado" });
    // Um código antigo que ainda fale não desfaz a aprovação.
    expect(chega(aprovada, { evento: "venceu" })).toEqual(aprovada);
    expect(reduzir(aprovada, { tipo: "seguir-aprovada" }).passo).toBe("dono");
  });

  it("o código vencido troca sozinho, e o novo sabe que é novo", () => {
    const venceu = chega(noCodigo, { evento: "codigo", codigo: "R7M2PX", expiraEm: "x" }, { evento: "venceu" });
    expect(venceu.registro).toEqual({ tipo: "parado", trocou: true });
    expect(chega(venceu, { evento: "codigo", codigo: "K4T9WB", expiraEm: "x" }).registro).toEqual({ tipo: "esperando", codigo: "K4T9WB", trocou: true });
  });

  it("sem o módulo fica no código até escolher Registrar depois", () => {
    const semModulo = chega(noCodigo, { evento: "sem-modulo" });
    expect(semModulo).toMatchObject({ passo: "registro", registro: { tipo: "sem-modulo" } });
    const depois = reduzir(semModulo, { tipo: "registrar-depois" });
    expect(anotacao(depois)).toEqual({ passo: "dono", registro: "depois" });
  });

  it("na máquina de uma pessoa a conta encerra; nas outras, as contas se somam", () => {
    const noDono: Estado = { ...noCodigo, passo: "dono" };
    expect(reduzir(noDono, { tipo: "conta-criada", login: "ana" })).toMatchObject({ passo: "pronto", contas: ["ana"] });
    for (const papel of ["sede", "autonoma"] as const) {
      const duas = ["ana", "bia"].reduce((s, login) => reduzir(s, { tipo: "conta-criada", login }), { ...noDono, papel } as Estado);
      expect(duas).toMatchObject({ passo: "dono", contas: ["ana", "bia"] });
      expect(reduzir(duas, { tipo: "concluir" }).passo).toBe("pronto");
    }
  });

  it("na que trabalha sozinha a pergunta 4 é o nome, e a conta de uma pessoa volta a ele", () => {
    const noNome: Estado = { ...noCodigo, papel: "autonoma", passo: "dono" };
    const conta = { nome: "Oficina", email: "" };
    const criando = reduzir(noNome, { tipo: "criar-conta", conta });
    expect(criando).toMatchObject({ passo: "dono", criandoConta: true, conta });
    expect(reduzir(criando, { tipo: "voltar-ao-nome" })).toMatchObject({ criandoConta: false, conta });
    expect(reduzir(criando, { tipo: "conta-criada", login: "ana" })).toMatchObject({ passo: "dono", criandoConta: false, conta, contas: ["ana"] });
    // Voltar ao começo e refazer cai no nome, e não em "Contas pessoais".
    const refeita = reduzir(reduzir(criando, { tipo: "voltar-ao-papel" }), { tipo: "papel-definido", papel: "autonoma", nome: "n" });
    expect(reduzir(refeita, { tipo: "registrar-depois" })).toMatchObject({ passo: "dono", criandoConta: false, conta });
    const pronto = reduzir(noNome, { tipo: "nome-guardado", conta, aviso: null });
    expect(pronto.passo).toBe("pronto");
    expect(lateral(pronto)[3].texto).toBe("✓ Nome: Oficina");
    // A máquina parou com a conta de uma pessoa pela metade: volta a ela, com o nome já guardado.
    const ana = { id: null, nome: "Ana Exemplo", email: "ana@exemplo.com" };
    expect(estadoDe({ ...DO_COMECO, pessoa: ana, conta: { nome: "Oficina", email: null } })).toMatchObject({ criandoConta: true, conta });
  });

  it("a lateral diz o que já foi respondido", () => {
    expect(lateral(noCodigo)).toEqual([
      { passo: "papel", texto: "✓ De uma pessoa", situacao: "feito" },
      { passo: "rede", texto: "✓ Rede: Rede Exemplo", situacao: "feito" },
      { passo: "registro", texto: "3. Código", situacao: "agora" },
      { passo: "dono", texto: "4. De quem é", situacao: "falta" },
    ]);
    expect(lateral({ ...noCodigo, papel: "autonoma" })[3].texto).toBe("4. Nome");
    expect(lateral({ ...noCodigo, papel: "sede" })[3].texto).toBe("4. Contas pessoais");
  });

  it("o código aparece em dois blocos", () => {
    expect(formatarCodigo("R7M2PX")).toBe("R7M 2PX");
    expect(formatarCodigo("ABC")).toBe("ABC");
  });
});
