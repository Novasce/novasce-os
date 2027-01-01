import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "../App";
import * as ponte from "../ponte";
import { ACESSOS, NO_MEIO, notaDoAcesso } from "../textos";
import type { Acesso, EstadoMaquina, Qual } from "../tipos";

vi.mock("../ponte");

const MAQUINA: EstadoMaquina = { nome: "Oficina", email: "maquina@exemplo.com", numero: "novasce-autonoma-3f2a", administra: true };
const acesso = (qual: Qual, p: Partial<Acesso> = {}): Acesso => ({ qual, de: "ninguem", conta: null, sai: false, abre: false, ...p });
const CLAUDE = acesso("claude", { de: "pessoa", conta: "ana@exemplo.com", sai: true, abre: true });
const LISTA = (Object.keys(ACESSOS) as Qual[]).map((q) => (q === "claude" ? CLAUDE : q === "registro" ? acesso(q, { de: "maquina", abre: true }) : q === "codex" ? acesso(q, { de: "nao-sei", sai: true, abre: true }) : acesso(q)));

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(ponte.movimento).mockResolvedValue(1);
  vi.mocked(ponte.aoPedirParte).mockReturnValue(() => undefined);
  vi.mocked(ponte.aoMudarInternet).mockReturnValue(() => undefined);
  vi.mocked(ponte.redeLer).mockResolvedValue({ internet: { tem: true, porque: null, desde: null, desdeQueLigou: false }, cabo: true, wifi: "ligado", soDaConta: false, podeTrocar: true, daSala: false, redes: [] });
  vi.mocked(ponte.redeProcurar).mockResolvedValue();
  vi.mocked(ponte.parteInicial).mockResolvedValue("maquina");
  vi.mocked(ponte.trabalhaSozinha).mockResolvedValue(true);
  vi.mocked(ponte.maquinaLer).mockResolvedValue(MAQUINA);
  vi.mocked(ponte.maquinaCuida).mockResolvedValue({ cuida: { tipo: "pessoa", nome: "Ana Exemplo" }, noTenancy: "novasce-autonoma-3f2a" });
  vi.mocked(ponte.maquinaAcessos).mockResolvedValue(LISTA);
  vi.mocked(ponte.maquinaRodada).mockResolvedValue(false);
});

const botao = (name: string | RegExp) => screen.getByRole("button", { name });
const linha = (nome: string) => screen.getByText(nome, { selector: ".cima span" }).closest("li")!;
const pe = () => within(screen.getByRole("contentinfo"));
const abrir = async () => {
  render(<App />);
  await screen.findByLabelText("Nome");
};
const conferida = async () => {
  await abrir();
  await userEvent.click(botao("Conferir"));
  await pe().findByText("Conferido agora.");
};

describe("A conta da máquina", () => {
  it("só existe na que trabalha sozinha: nas outras não há a parte, nem pedindo por ela", async () => {
    vi.mocked(ponte.trabalhaSozinha).mockResolvedValue(false);
    render(<App />);
    expect(await screen.findByRole("heading", { level: 1 })).toHaveTextContent("A sua rede");
    expect(screen.queryByRole("button", { name: "A máquina" })).toBeNull();
    expect(ponte.maquinaLer).not.toHaveBeenCalled();
  });

  it("mostra quem cuida, o número e o nome no Tenancy, e não pede a senha para abrir", async () => {
    await abrir();
    expect(await screen.findByText("Ana Exemplo")).toBeInTheDocument();
    expect(screen.getByText("novasce-autonoma-3f2a")).toBeInTheDocument();
    expect(screen.getByText("Aparece como novasce-autonoma-3f2a. Troque lá, em Máquinas")).toBeInTheDocument();
    expect(screen.getAllByText("Não sei")).toHaveLength(Object.keys(ACESSOS).length);
    expect(ponte.maquinaAcessos).not.toHaveBeenCalled();
  });

  it("guardar o nome e o e-mail diz como o git passa a sair", async () => {
    vi.mocked(ponte.maquinaGravar).mockResolvedValue(true);
    await abrir();
    await userEvent.clear(screen.getByLabelText("Nome"));
    expect(botao("Guardar")).toHaveAttribute("aria-disabled", "true");
    await userEvent.type(screen.getByLabelText("Nome"), "Bancada{Enter}");
    expect(ponte.maquinaGravar).toHaveBeenCalledWith("Bancada", "maquina@exemplo.com");
    expect(await pe().findByText("Guardado. O que ela gravar no git sai como Bancada.")).toBeInTheDocument();
  });

  it("sem e-mail avisa, não inventa e diz que o autor ficou como estava", async () => {
    vi.mocked(ponte.maquinaLer).mockResolvedValue({ ...MAQUINA, email: null });
    vi.mocked(ponte.maquinaGravar).mockResolvedValue(false);
    await abrir();
    expect(screen.getByText("Falta o e-mail: o autor do git não mudou.")).toBeInTheDocument();
    expect(screen.getByLabelText("E-mail")).toHaveValue("");
    await userEvent.click(botao("Guardar"));
    expect(ponte.maquinaGravar).toHaveBeenCalledWith("Oficina", "");
    expect(await pe().findByText("Nome guardado. Sem e-mail, o autor do git ficou como estava.")).toBeInTheDocument();
  });

  it("a falha diz o que houve, mantém o que foi digitado e deixa tentar de novo", async () => {
    vi.mocked(ponte.maquinaGravar).mockRejectedValueOnce({ tipo: "nao-deu", mensagem: "A senha de administrador não foi aceita, ou o pedido foi cancelado." }).mockResolvedValue(true);
    await abrir();
    await userEvent.type(screen.getByLabelText("Nome"), " 2");
    await userEvent.click(botao("Guardar"));
    expect(await pe().findByText(/senha de administrador não foi aceita/)).toBeInTheDocument();
    expect(screen.getByLabelText("Nome")).toHaveValue("Oficina 2");
    await userEvent.click(botao("Guardar"));
    expect(await pe().findByText(/^Guardado/)).toBeInTheDocument();
  });

  it("conferida, cada linha diz de quem é e só oferece o que dá para fazer", async () => {
    await conferida();
    const claude = within(linha("Claude"));
    expect(claude.getByText("De uma pessoa")).toBeInTheDocument();
    expect(claude.getByText(/^Entrou com ana@exemplo\.com\./)).toBeInTheDocument();
    const registro = within(linha("Registro no Tenancy"));
    expect(registro.getByText("Desta máquina")).toBeInTheDocument();
    expect(registro.queryByRole("button", { name: /^Tirar/ })).toBeNull();
    await userEvent.click(registro.getByRole("button", { name: "Abrir a página de Registro no Tenancy" }));
    expect(ponte.maquinaAbrir).toHaveBeenCalledWith("registro");
    expect(within(linha("Codex")).getByText("Não sei")).toBeInTheDocument();
    const drive = within(linha("Google Drive"));
    expect(drive.getByText("Sem acesso")).toBeInTheDocument();
    expect(drive.queryByRole("button")).toBeNull();
  });

  it("tirar pede dois toques, diz o que para, e o segundo toque no mesmo lugar desiste", async () => {
    vi.mocked(ponte.maquinaTirar).mockResolvedValue(LISTA.map((a) => (a.qual === "claude" ? acesso("claude") : a)));
    await conferida();
    await userEvent.click(botao("Tirar desta máquina: Claude"));
    expect(screen.getByText("Os agentes param até alguém entrar no Claude de novo.")).toBeInTheDocument();
    expect(botao("Agora não")).toHaveFocus();
    await userEvent.click(botao("Agora não"));
    expect(ponte.maquinaTirar).not.toHaveBeenCalled();
    await userEvent.click(botao("Tirar desta máquina: Claude"));
    await userEvent.click(botao("Sim, tirar"));
    expect(ponte.maquinaTirar).toHaveBeenCalledTimes(1);
    expect(ponte.maquinaTirar).toHaveBeenCalledWith("claude");
    expect(await pe().findByText("Claude: saiu desta máquina. Lá fora nada mudou.")).toBeInTheDocument();
    expect(within(linha("Claude")).getByText("Sem acesso")).toBeInTheDocument();
  });

  it("com os agentes numa rodada, avisa antes do segundo toque", async () => {
    let responde: (rodando: boolean) => void = () => undefined;
    vi.mocked(ponte.maquinaRodada).mockReturnValueOnce(new Promise((r) => { responde = r; }));
    await conferida();
    expect(ponte.maquinaRodada).not.toHaveBeenCalled();
    await userEvent.click(botao("Tirar desta máquina: Claude"));
    // Enquanto não sabe, o segundo toque não anda.
    await userEvent.click(botao("Sim, tirar"));
    expect(ponte.maquinaTirar).not.toHaveBeenCalled();
    responde(true);
    expect(await screen.findByText(/^Os agentes estão numa rodada agora, e ela pode parar no meio\./)).toBeInTheDocument();
    // É um aviso: quem administra ainda pode tirar.
    await waitFor(() => expect(botao("Sim, tirar")).not.toHaveAttribute("aria-disabled"));
  });

  it("o que não saiu continua na lista, com a frase e o botão de tentar de novo", async () => {
    vi.mocked(ponte.maquinaTirar).mockRejectedValue({ tipo: "nao-deu", mensagem: "O Claude não confirmou a saída. O acesso pode continuar aqui. Tente de novo." });
    await conferida();
    await userEvent.click(botao("Tirar desta máquina: Claude"));
    await userEvent.click(botao("Sim, tirar"));
    expect(await pe().findByText(/não confirmou a saída/)).toBeInTheDocument();
    await waitFor(() => expect(botao("Tirar desta máquina: Claude")).toBeInTheDocument());
  });

  it("quem não administra lê, e não muda nada", async () => {
    vi.mocked(ponte.maquinaLer).mockResolvedValue({ ...MAQUINA, administra: false });
    await abrir();
    expect(screen.getByLabelText("Nome")).toBeDisabled();
    expect(screen.getByText(/Quem muda isto é quem administra a máquina/)).toBeInTheDocument();
    await userEvent.click(botao("Guardar"));
    await userEvent.click(botao("Conferir"));
    expect(ponte.maquinaGravar).not.toHaveBeenCalled();
    expect(ponte.maquinaAcessos).not.toHaveBeenCalled();
  });

  it("todo acesso que sai diz o que para de funcionar, e nenhum texto usa travessão nem ponto do meio", () => {
    expect(NO_MEIO).not.toMatch(/[\u2014\u2013\u00b7]/);
    for (const q of ["git", "claude", "codex", "drive"] as const) expect(ACESSOS[q].para).toBeTruthy();
    for (const q of Object.keys(ACESSOS) as Qual[])
      for (const a of [null, acesso(q), acesso(q, { de: "pessoa", conta: "ana@exemplo.com" }), acesso(q, { de: "maquina" })])
        expect(ACESSOS[q].nome + notaDoAcesso(q, a) + (ACESSOS[q].para ?? "")).not.toMatch(/[\u2014\u2013\u00b7]/);
  });
});
