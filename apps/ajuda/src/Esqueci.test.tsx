import { render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Esqueci } from "./Esqueci";
import * as ponte from "./ponte";

vi.mock("./ponte");

describe("Esqueci a senha", () => {
  it("QR com os textos da prancha 15", async () => {
    vi.mocked(ponte.esqueci).mockResolvedValue({ svg: "<svg data-qr></svg>", titulo: "Esqueceu a senha, Luan?", linha: "Só quem administra troca a senha deste computador." });
    const { container } = render(<Esqueci voltar={() => {}} />);
    await waitFor(() => expect(screen.getByRole("heading")).toHaveTextContent("Esqueceu a senha, Luan?"));
    expect(screen.getByText("Sem celular, fale com quem cuida das máquinas.")).toBeInTheDocument();
    expect(container.querySelector("[data-qr]")).not.toBeNull();
    for (const t of [/^Nada\. A sua conta no Tenancy/, /conferir que é você e trocar a senha, com a máquina na mão/, /^Os seus arquivos\./]) expect(screen.getByText(t)).toBeInTheDocument();
  });

  it("máquina sem registro diz o que fazer", async () => {
    vi.mocked(ponte.esqueci).mockRejectedValue("Esta máquina ainda não foi registrada. Fale com quem administra.");
    render(<Esqueci voltar={() => {}} />);
    expect(await screen.findByText("Esta máquina ainda não foi registrada. Fale com quem administra.")).toBeInTheDocument();
    // Sem o código, as três respostas continuam valendo.
    expect(screen.getByText(/^Os seus arquivos\./)).toBeInTheDocument();
  });
});
