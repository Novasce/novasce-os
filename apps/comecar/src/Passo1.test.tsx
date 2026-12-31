import { InternetAgora } from "@novasce/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { Passo1 } from "./Passo1";
import * as ponte from "./ponte";
import { estadoDeTeste, FORA, MUDA, TEM } from "./teste-dados";

vi.mock("./ponte");

const codigo = { codigo: "ABCD-EFGH", url: "https://t/os/entrar", intervalo: 0.01 };
const mostrar = (aoTerminar = () => {}) => {
  const atualizar = vi.fn(async () => null);
  render(<Passo1 estado={{ ...estadoDeTeste, pessoa: { firstName: "Luan", name: "Luan Exemplo", email: "luan@exemplo.com" } }} atualizar={atualizar} aoTerminar={aoTerminar} />);
  return atualizar;
};

describe("passo 1", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(ponte.abrirUrl).mockResolvedValue();
    vi.mocked(ponte.tenancyIniciar).mockResolvedValue(codigo);
    vi.mocked(ponte.tenancyEsperar).mockResolvedValue("pendente");
  });

  it("diz para que serve antes de pedir, mostra o código e abre o navegador", async () => {
    mostrar();
    expect(screen.getByText(/É onde ficam as suas tarefas/)).toBeInTheDocument();
    expect(await screen.findByText("ABCD-EFGH")).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Esperando você aprovar no navegador.");
    await userEvent.click(screen.getByRole("button", { name: "Entrar no Tenancy" }));
    expect(ponte.abrirUrl).toHaveBeenCalledWith("https://t/os/entrar");
  });

  it("aprovado, diz oi e o mesmo botão vira Continuar", async () => {
    vi.mocked(ponte.tenancyEsperar).mockResolvedValue("pronto");
    const fim = vi.fn();
    const atualizar = mostrar(fim);
    expect(await screen.findByText("Feito. Oi, Luan.")).toBeInTheDocument();
    expect(atualizar).toHaveBeenCalled();
    expect(fim).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: "Entrar no Tenancy" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Continuar" }));
    expect(fim).toHaveBeenCalledTimes(1);
  });

  it("sem rede para pedir o código: diz e deixa tentar de novo", async () => {
    vi.mocked(ponte.tenancyIniciar).mockRejectedValueOnce({ tipo: "sem-internet", mensagem: "Sem internet. Nada do que você já fez se perdeu." });
    mostrar();
    expect(await screen.findByText("Sem internet. Nada do que você já fez se perdeu.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Abrir o Wi-Fi" }));
    expect(ponte.abrirWifi).toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Tentar de novo" }));
    expect(await screen.findByText("ABCD-EFGH")).toBeInTheDocument();
  });

  it("rede que cai na espera não joga o código fora: quando volta, termina com ele", async () => {
    vi.mocked(ponte.tenancyEsperar).mockRejectedValue({ tipo: "sem-internet", mensagem: "Sem internet." });
    mostrar();
    expect(await screen.findByText(/O código continua valendo/)).toBeInTheDocument();
    expect(screen.getByText("ABCD-EFGH")).toBeInTheDocument();
    vi.mocked(ponte.tenancyEsperar).mockResolvedValue("pronto");
    expect(await screen.findByText("Feito. Oi, Luan.")).toBeInTheDocument();
    expect(ponte.tenancyIniciar).toHaveBeenCalledTimes(1);
  });

  it("sem internet não fica batendo na rede: espera o aviso e segue com o mesmo código", async () => {
    const tela = (i: typeof FORA) => <InternetAgora.Provider value={i}><Passo1 estado={{ ...estadoDeTeste, pessoa: { firstName: "Luan", name: "Luan Exemplo", email: "luan@exemplo.com" } }} atualizar={async () => null} aoTerminar={() => {}} /></InternetAgora.Provider>;
    const { rerender } = render(tela(TEM));
    await screen.findByText("ABCD-EFGH");
    rerender(tela(FORA));
    expect(await screen.findByText(/segue sozinho quando ela voltar/)).toBeInTheDocument();
    const pedidos = vi.mocked(ponte.tenancyEsperar).mock.calls.length;
    await new Promise((r) => setTimeout(r, 120));
    expect(ponte.tenancyEsperar).toHaveBeenCalledTimes(pedidos);
    vi.mocked(ponte.tenancyEsperar).mockResolvedValue("pronto");
    rerender(tela(TEM));
    expect(await screen.findByText("Feito. Oi, Luan.")).toBeInTheDocument();
    expect(ponte.tenancyIniciar).toHaveBeenCalledTimes(1);
  });

  it("com rede ligada e sem resposta, a espera segue no mesmo ritmo e a aprovação passa", async () => {
    const tela = (i: typeof FORA) => <InternetAgora.Provider value={i}><Passo1 estado={{ ...estadoDeTeste, pessoa: { firstName: "Luan", name: "Luan Exemplo", email: "luan@exemplo.com" } }} atualizar={async () => null} aoTerminar={() => {}} /></InternetAgora.Provider>;
    const { rerender } = render(tela(TEM));
    await screen.findByText("ABCD-EFGH");
    rerender(tela(MUDA));
    await new Promise((r) => setTimeout(r, 40));
    expect(screen.queryByText(/Sem internet/)).toBeNull();
    vi.mocked(ponte.tenancyEsperar).mockResolvedValue("pronto");
    expect(await screen.findByText("Feito. Oi, Luan.")).toBeInTheDocument();
  });

  it("abriu sem internet: o código chega sozinho quando ela volta", async () => {
    vi.mocked(ponte.tenancyIniciar).mockRejectedValueOnce({ tipo: "sem-internet", mensagem: "Sem internet. Nada do que você já fez se perdeu." });
    const tela = (i: typeof FORA) => <InternetAgora.Provider value={i}><Passo1 estado={estadoDeTeste} atualizar={async () => null} aoTerminar={() => {}} /></InternetAgora.Provider>;
    const { rerender } = render(tela(FORA));
    expect(await screen.findByText(/Continua sozinho quando ela voltar/)).toBeInTheDocument();
    rerender(tela(TEM));
    expect(await screen.findByText("ABCD-EFGH")).toBeInTheDocument();
  });

  it("serviço que falha na espera: tentar de novo continua do mesmo código", async () => {
    vi.mocked(ponte.tenancyEsperar).mockRejectedValueOnce({ tipo: "sem-servico", mensagem: "O serviço da máquina não respondeu." });
    mostrar();
    await userEvent.click(await screen.findByRole("button", { name: "Tentar de novo" }));
    expect(await screen.findByText("Esperando você aprovar no navegador.")).toBeInTheDocument();
    expect(ponte.tenancyIniciar).toHaveBeenCalledTimes(1);
  });

  it("código vencido: diz e pede outro", async () => {
    vi.mocked(ponte.tenancyEsperar).mockRejectedValueOnce({ tipo: "recusado", mensagem: "O código venceu ou já foi usado. Peça outro." });
    mostrar();
    expect(await screen.findByText("O código venceu ou já foi usado. Peça outro.")).toBeInTheDocument();
    expect(screen.queryByText("ABCD-EFGH")).toBeNull();
    vi.mocked(ponte.tenancyIniciar).mockResolvedValue({ ...codigo, codigo: "WXYZ-1234" });
    await userEvent.click(screen.getByRole("button", { name: "Pedir outro código" }));
    expect(await screen.findByText("WXYZ-1234")).toBeInTheDocument();
  });

  it("navegador que não abre: diz o endereço para abrir à mão", async () => {
    vi.mocked(ponte.abrirUrl).mockRejectedValue({ tipo: "recusado", mensagem: "xdg-open: erro" });
    mostrar();
    await screen.findByText("ABCD-EFGH");
    await userEvent.click(screen.getByRole("button", { name: "Entrar no Tenancy" }));
    expect(await screen.findByText("O navegador não abriu. Abra https://t/os/entrar nele e digite o código.")).toBeInTheDocument();
  });
});
