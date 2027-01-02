import { expect, test, type Page } from "@playwright/test";

const ABRE = "http://localhost:4314/";
const lugares = (page: Page, seletores: string[]) =>
  page.evaluate((s) => s.map((x) => { const r = document.querySelector(x)!.getBoundingClientRect(); return [x, r.x, r.y, r.width, r.height]; }), seletores);

test("Ajustes: título, conteúdo e linha de baixo ficam no mesmo lugar em toda parte e todo estado", async ({ page }) => {
  const FIXOS = [".partes", ".onda", ".topo", ".conteudo", ".pe", ".pe .status"];
  const visto: Record<string, unknown> = {};
  for (const parte of ["rede", "som", "letra", "conta", "maquina", "atualizacao"])
    for (const cena of ["normal", "carregando", "erro", "vazio", "sem-permissao", "sem-rede", "desatualizado"]) {
      await page.goto(`${ABRE}?parte=${parte}&cena=${cena}`);
      if (cena === "carregando") await expect(page.locator(".esqueleto").first()).toBeVisible();
      else if (cena === "desatualizado") await expect(page.getByText(/o que valia às/)).toBeVisible();
      else await expect(page.locator(".parte[aria-busy=false]")).toBeVisible();
      const agora = await lugares(page, FIXOS);
      // Sem o link do painel completo, a linha de baixo da Atualização é mais larga: compara com ela mesma.
      const grupo = parte === "atualizacao" || parte === "maquina" ? "sem-link" : "com-link";
      visto[grupo] ??= agora;
      expect(agora, `${parte}, ${cena}`).toEqual(visto[grupo]);
      expect(await page.evaluate(() => [document.documentElement.scrollHeight - innerHeight, document.documentElement.scrollWidth - innerWidth]), `${parte}, ${cena}`).toEqual([0, 0]);
    }
});

test("Ajustes: cada motivo da falta de internet cabe, no mesmo lugar", async ({ page }) => {
  const visto: unknown[] = [];
  for (const [busca, frase] of [
    ["porque=wifi-desligado", "Desde as 14:05. O Wi-Fi está desligado."],
    ["porque=wifi-mudo", "Desde as 14:05. O Wi-Fi está ligado, mas a rede não responde."],
    ["porque=pagina", "Desde as 14:05. A rede pede que você entre numa página. Abra o navegador para continuar."],
    ["porque=sem-rede&ligou", "Desde que o computador ligou, às 14:05. Nenhuma rede está conectada."],
  ]) {
    await page.goto(`${ABRE}?parte=rede&cena=sem-rede&${busca}`);
    await expect(page.getByText(frase)).toBeVisible();
    await expect(page.getByText("O pedido de ajuda, que sai sozinho")).toBeVisible();
    visto.push(await lugares(page, [".topo", ".conteudo", ".sem-internet", ".pe"]));
  }
  for (const v of visto) expect(v).toEqual(visto[0]);
});

test("Ajustes: a senha abre na linha da rede e nada em volta se mexe, nem conectando, nem com erro", async ({ page }) => {
  await page.goto(`${ABRE}?parte=rede`);
  const vizinho = page.getByRole("button", { name: /Vizinho/ });
  await expect(vizinho).toBeVisible();
  const linhas = () => page.evaluate(() => [...document.querySelectorAll(".linha, .topo, .pe")].map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; }));
  const antes = await linhas();
  await vizinho.click();
  expect(await linhas()).toEqual(antes);
  await page.getByLabel("Senha de Vizinho Exemplo").fill("errada123");
  const botao = page.locator(".entrar");
  const lugar = await botao.boundingBox();
  await botao.click();
  await expect(botao).toHaveText("Conectando");
  expect(await botao.boundingBox()).toEqual(lugar);
  expect(await linhas()).toEqual(antes);
  await expect(page.getByText(/não serviu/)).toBeVisible();
  expect(await linhas()).toEqual(antes);
});

test("Ajustes: cabe na janela menor e nada passa da largura", async ({ page }) => {
  await page.setViewportSize({ width: 860, height: 480 });
  for (const parte of ["rede", "som", "letra", "conta", "maquina", "atualizacao", "completos"]) {
    await page.goto(`${ABRE}?parte=${parte}`);
    await expect(page.locator(".parte[aria-busy=false]")).toBeVisible();
    expect(await page.evaluate(() => { const c = document.querySelector(".conteudo")!; return [document.documentElement.scrollHeight - innerHeight, c.scrollWidth - c.clientWidth]; }), parte).toEqual([0, 0]);
  }
});

test("Ajustes: reiniciar em dois toques não mexe nas versões", async ({ page }) => {
  await page.goto(`${ABRE}?parte=atualizacao`);
  const primeiro = page.getByRole("button", { name: "Reiniciar agora" });
  const lugar = await primeiro.boundingBox();
  const versoes = await lugares(page, [".versoes"]);
  await primeiro.click();
  expect(await page.getByRole("button", { name: "Agora não" }).boundingBox()).toEqual(lugar);
  expect(await lugares(page, [".versoes"])).toEqual(versoes);
});

for (const width of [1060, 860])
  test(`Ajustes, ${width} de largura: a conta da máquina confere, confirma, tira e falha sem mexer em nada em volta`, async ({ page }) => {
    const linhas = () => page.evaluate(() => [...document.querySelectorAll(".dados, .dados .nv-botao, .cabeca-acessos, .conferir, .versoes .linha, .acesso, .o-acesso, .lado-a, .lado-b, .topo, .pe")].map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; }));
    const cortados = () => page.evaluate(() => [...document.querySelectorAll(".nota-acesso, .cima, .versoes dd, .pe .status")].filter((e) => e.scrollHeight > e.clientHeight + 1 || e.scrollWidth > e.clientWidth + 1).map((e) => e.textContent));
    for (const busca of ["", "&falha", "&nao-sai", "&sem-email", "&rodada"]) {
      await page.setViewportSize({ width, height: 2000 });
      await page.goto(`${ABRE}?parte=maquina${busca}`);
      await expect(page.getByText("Ana Exemplo")).toBeVisible();
      const antes = await linhas();
      const igual = async (quando: string) => {
        expect(await linhas(), `${width}${busca}: ${quando}`).toEqual(antes);
        expect(await cortados(), `${width}${busca}: ${quando}`).toEqual([]);
      };
      await page.getByRole("button", { name: "Conferir" }).click();
      await expect(page.getByText("Conferindo")).toBeVisible();
      await igual("conferindo");
      if (busca === "&falha") {
        await expect(page.getByText(/senha de administrador não foi aceita/)).toBeVisible();
        await igual("falhou");
        continue;
      }
      await expect(page.getByText("Conferido agora.")).toBeVisible();
      await igual("conferida");
      for (const nome of ["Autor do git", "Claude", "Codex"]) {
        const primeiro = page.getByRole("button", { name: `Tirar desta máquina: ${nome}` });
        const lugar = await primeiro.boundingBox();
        await primeiro.click();
        if (busca === "&rodada") await expect(page.getByText(/estão numa rodada/)).toBeVisible();
        await igual(`confirmando ${nome}`);
        expect(await page.getByRole("button", { name: "Agora não" }).boundingBox()).toEqual(lugar);
        await page.getByRole("button", { name: "Sim, tirar" }).click();
        await expect(page.getByText("Tirando")).toBeVisible();
        await igual(`tirando ${nome}`);
        await expect(page.getByText(busca === "&nao-sai" ? /não confirmou a saída/ : `${nome}: saiu desta máquina.`)).toBeVisible();
        await igual(`depois de ${nome}`);
      }
    }
  });

/** A volta de versão: do primeiro toque ao pedido feito, só o texto e os botões mudam. */
for (const [caso, busca, primeiro, segundo] of [
  ["voltar", "volta=antes", "Voltar", "Voltar e reiniciar"],
  ["voltar, com tudo o que muda junto", "volta=antes&avisos", "Voltar", "Voltar e reiniciar"],
  ["voltar, com conta que só existe lá", "volta=antes&so-la", "Voltar", "Voltar e reiniciar"],
  ["voltar, com o sistema recusando", "volta=antes&recusa", "Voltar", "Voltar e reiniciar"],
  ["ir para a nova", "volta=nova&dias=3", "Ir para a nova", "Ir e reiniciar"],
  ["ir para a nova, com as contas lá", "volta=nova&dias=3&fora", "Ir para a nova", "Ir e reiniciar"],
] as const)
  test(`Ajustes: ${caso} em dois toques não move nada`, async ({ page }) => {
    await page.goto(`${ABRE}?parte=atualizacao&${busca}`);
    const FIXOS = [".topo", ".conteudo", ".nova", ".versoes", ".outra", ".outra dt", ".pe", ".pe .status"];
    const toque = page.getByRole("button", { name: primeiro, exact: true });
    const lugar = await toque.boundingBox();
    const antes = await lugares(page, FIXOS);
    await toque.click();
    expect(await page.getByRole("button", { name: "Deixar como está" }).boundingBox()).toEqual(lugar);
    const ultimo = page.getByRole("button", { name: segundo });
    await expect(ultimo).not.toHaveAttribute("aria-disabled");
    expect(await lugares(page, FIXOS)).toEqual(antes);
    // O texto inteiro cabe no lugar dele.
    expect(await page.evaluate(() => { const d = document.querySelector(".outra dd")!; return d.scrollHeight - d.clientHeight; })).toBe(0);
    const onde = await ultimo.boundingBox();
    await ultimo.click();
    await expect(page.getByText("Pedindo à máquina.")).toBeVisible();
    expect(await ultimo.boundingBox()).toEqual(onde);
    expect(await lugares(page, FIXOS)).toEqual(antes);
    await expect(page.getByText(busca.includes("recusa") ? /Faltou espaço/ : /Fechando tudo/)).toBeVisible();
    expect(await lugares(page, FIXOS)).toEqual(antes);
  });

test("Ajustes: a volta ocupa o mesmo lugar em todo estado", async ({ page }) => {
  const visto: unknown[] = [];
  for (const busca of ["volta=antes", "volta=antes&time", "volta=antes&aberto", "volta=nova&dias=0", "volta=nova&dias=16", "volta=nova&dias=16&time", "volta=pedida", "volta=nenhuma", "volta=nova&fora", "volta=nova&fora&pedida", "volta=antes&fora&pedida", "volta=nova&dias=3&prazo", "volta=antes&so-la"]) {
    await page.goto(`${ABRE}?parte=atualizacao&${busca}`);
    await expect(page.locator(".outra")).toBeVisible();
    if (busca.includes("aberto")) {
      await page.getByRole("button", { name: "Voltar", exact: true }).click();
      await expect(page.getByText(/A conta de bia/)).toBeVisible();
    }
    visto.push(await lugares(page, [".topo", ".conteudo", ".nova", ".versoes", ".outra", ".pe"]));
    expect(await page.evaluate(() => ["html", ".conteudo", ".outra dd"].map((s) => { const e = document.querySelector(s)!; return e.scrollHeight - e.clientHeight; })), busca).toEqual([0, 0, 0]);
  }
  for (const v of visto) expect(v).toEqual(visto[0]);
});

test("Ajustes: o interruptor da pergunta à IA diz o que sai antes de ligar, e ligar não mexe em nada", async ({ page }) => {
  for (const [largura, altura] of [[1200, 800], [1000, 576]]) {
    await page.setViewportSize({ width: largura, height: altura });
    await page.goto(`${ABRE}?parte=conta&ia`);
    const caixa = page.getByRole("checkbox", { name: /Perguntar à IA pela busca/ });
    await expect(caixa).not.toBeChecked();
    await expect(page.getByText(/Vai para a Anthropic/)).toBeVisible();
    const lugar = () => lugares(page, [".topo", ".conteudo", ".quem", ".sobre-a-ia", ".pe"]);
    const antes = await lugar();
    // No tamanho em que a janela abre, tudo o que sai do computador se lê sem rolar.
    expect(await page.evaluate(() => { const c = document.querySelector(".conteudo")!; return c.scrollHeight - c.clientHeight; })).toBe(0);
    await caixa.click();
    await expect(page.getByText(/próxima vez que você abrir a busca/)).toBeVisible();
    await expect(caixa).toBeChecked();
    expect(await lugar()).toEqual(antes);
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBe(0);
  }
  await page.goto(`${ABRE}?parte=conta`);
  await expect(page.getByText("Ana Exemplo")).toBeVisible();
  await expect(page.getByText(/IA/)).toHaveCount(0);
});
