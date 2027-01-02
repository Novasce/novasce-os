import { readFileSync } from "node:fs";
import { expect, test, type Page } from "@playwright/test";

/** Os cinco apps, tela a tela: passar, focar e apertar cada controle não move nada (0 px). */
type Falso = { rotulo: string; respostas: Record<string, unknown> };

/** Um Tauri de mentira para os apps que não têm ponte falsa (Preparar e Voz). */
const tauri = ({ rotulo, respostas }: Falso) => {
  const chamadas: Record<number, (e: unknown) => void> = {};
  const ouvintes: Record<string, number[]> = {};
  let n = 0;
  Object.assign(window, {
    __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => undefined },
    __TAURI_INTERNALS__: {
      metadata: { currentWindow: { label: rotulo }, currentWebview: { label: rotulo } },
      transformCallback: (f: (e: unknown) => void) => { chamadas[(n += 1)] = f; return n; },
      invoke: async (cmd: string, a: { event: string; handler: number }) => {
        if (cmd === "plugin:event|listen") (ouvintes[a.event] ??= []).push(a.handler);
        return respostas[cmd] ?? null;
      },
    },
    emitir: (evento: string, payload: unknown) => (ouvintes[evento] ?? []).forEach((id) => chamadas[id]({ event: evento, payload })),
  });
};
const emitir = (page: Page, evento: string, payload: unknown) =>
  page.evaluate(([e, p]) => (window as unknown as { emitir: (e: string, p: unknown) => void }).emitir(e as string, p), [evento, payload] as const);

const PREPARAR: Falso = {
  rotulo: "main",
  respostas: {
    comecar: { passo: "papel", registro: null, pessoa: null, refazendo: false, papel: null, contas: [], nome: "novasce" },
    definir_papel: "novasce-notebook-3f2a",
    placa_de_video: { nvidia: null, nvidiaAntiga: false, varianteDaImagem: "padrao" },
    rede_ler: {
      internet: { tem: true, porque: null, desde: null, desdeQueLigou: false }, cabo: false, wifi: "ligado", soDaConta: false, podeTrocar: true, daSala: false,
      redes: [
        { id: "a", nome: "Rede Exemplo", sinal: 82, seguranca: "senha", conectada: true, guardada: true },
        { id: "b", nome: "Outra rede", sinal: 41, seguranca: "senha", conectada: false, guardada: false },
        { id: "c", nome: "Empresa Exemplo", sinal: 41, seguranca: "outra", conectada: false, guardada: false },
      ],
    },
    listar_time: [{ id: "1", name: "Ana Exemplo", email: "ana@exemplo.com", role: "DEV" }],
    criar_conta: "ana",
  },
};

const medir = (page: Page) =>
  page.evaluate(() => [
    window.scrollY,
    ...[...document.querySelectorAll("body *")].map((e) => { const r = e.getBoundingClientRect(); return `${e.tagName}.${e.getAttribute("class") ?? ""} ${r.x} ${r.y} ${r.width} ${r.height}`; }),
  ]);

async function estadosNaoMovem(page: Page) {
  const controles = page.locator("button, input, textarea");
  const total = await controles.count();
  expect(total).toBeGreaterThan(0);
  for (let i = 0; i < total; i += 1) {
    const c = controles.nth(i);
    await c.scrollIntoViewIfNeeded();
    await page.mouse.move(0, 0);
    const antes = await medir(page);
    const b = await c.boundingBox();
    if (!b) continue;
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    expect(await medir(page)).toEqual(antes);
    await c.focus();
    expect(await medir(page)).toEqual(antes);
    await page.mouse.down();
    expect(await medir(page)).toEqual(antes);
    // Solta fora: aperta sem clicar.
    await page.mouse.move(0, 0);
    await page.mouse.up();
  }
}

for (const tela of ["boas-vindas", "passo1", "passo2", "passo3", "espacos", "de-volta", "de-volta&rede=fora", "fim"])
  test(`Começar, ${tela}: estado não move nada`, async ({ page }) => {
    await page.goto(`http://localhost:4310/?tela=${tela}&parado=1`);
    if (tela === "passo1") await expect(page.getByText("ABCD-EFGH")).toBeVisible();
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await estadosNaoMovem(page);
  });

for (const [nome, busca, pronto] of [
  ["Nesta tela", "tela=comecar", "Nesta tela: Começar"],
  ["Guias", "", "Fichas"],
  ["Pedir ajuda", "modo=pedir", /^Vai junto: \S/],
  ["Meus pedidos", "pedidos=todos", "Isso resolveu?"],
  ["Loja", "modo=loja", "Abrir"],
  ["Loja sem internet", "modo=loja&rede=fora", "Sem internet"],
  ["Senhas", "modo=senhas", "Abrir"],
  ["esqueci", "modo=esqueci", "Esqueceu a senha?"],
] as const)
  test(`Ajuda, ${nome}: estado não move nada`, async ({ page }) => {
    await page.goto(`http://localhost:4311/?${busca}`);
    if (nome === "Guias" || nome === "Meus pedidos") await page.getByRole("button", { name: nome }).click();
    await expect(page.getByText(pronto).first()).toBeVisible();
    await estadosNaoMovem(page);
  });

for (const parte of ["rede", "som", "letra&atrasada", "conta", "maquina", "atualizacao", "atualizacao&volta=nova", "atualizacao&volta=pedida", "completos"])
  test(`Ajustes, ${parte}: estado não move nada`, async ({ page }) => {
    await page.goto(`http://localhost:4314/?parte=${parte}`);
    await expect(page.locator(".parte[aria-busy=false]")).toBeVisible();
    // Com a troca pedida, o segundo botão só se liga depois de ler o que está aberto.
    if (parte.includes("pedida")) await expect(page.getByRole("button", { name: "Voltar e reiniciar" })).not.toHaveAttribute("aria-disabled");
    await estadosNaoMovem(page);
  });

test("Preparar: estado e escolha não movem nada, pergunta a pergunta", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await page.addInitScript(tauri, PREPARAR);
  await page.goto("http://localhost:4312/");
  await expect(page.getByText(/Nenhuma placa NVIDIA/)).toBeVisible();
  await estadosNaoMovem(page);
  const antes = await medir(page);
  await page.getByRole("radio", { name: "De uma pessoa" }).click();
  expect(await medir(page)).toEqual(antes);
  await page.getByRole("button", { name: "Continuar" }).click();

  await expect(page.getByText(/já está na internet/)).toBeVisible();
  await estadosNaoMovem(page);
  // Escolher outra rede abre o campo da senha e troca o botão, no mesmo lugar.
  const lugares = async () => [await page.getByLabel("Senha da rede").boundingBox(), await page.locator(".acoes").boundingBox(), await page.locator(".redes").boundingBox()];
  const semEscolha = await lugares();
  await page.getByRole("radio", { name: "Outra rede" }).click();
  await expect(page.getByLabel("Senha da rede")).toBeEnabled();
  expect(await lugares()).toEqual(semEscolha);
  await page.getByRole("radio", { name: "Rede Exemplo" }).click();
  await page.getByRole("button", { name: "Continuar" }).click();

  await expect(page.getByText("Pedindo um código ao Tenancy.")).toBeVisible();
  const semCodigo = await page.locator(".codigo").boundingBox();
  const linha = await page.locator(".linha-estado").boundingBox();
  await emitir(page, "registro", { evento: "codigo", codigo: "R7M2PX", expiraEm: "" });
  await expect(page.getByText("R7M 2PX")).toBeVisible();
  expect(await page.locator(".codigo").boundingBox()).toEqual(semCodigo);
  await emitir(page, "registro", { evento: "venceu" });
  await expect(page.getByText("O código venceu. Pedindo outro.")).toBeVisible();
  await emitir(page, "registro", { evento: "codigo", codigo: "K4T9WB", expiraEm: "" });
  await expect(page.getByText("K4T 9WB")).toBeVisible();
  expect(await page.locator(".codigo").boundingBox()).toEqual(semCodigo);
  expect(await page.locator(".linha-estado").boundingBox()).toEqual(linha);
  await emitir(page, "registro", { evento: "aprovado", maquina: "x" });
  await expect(page.getByText("Aprovada.", { exact: true })).toBeVisible();

  await page.getByRole("radio", { name: /Ana Exemplo/ }).click();
  await estadosNaoMovem(page);
  const semAviso = await page.locator(".acoes").boundingBox();
  await page.getByLabel("Senha da pessoa").fill("12345678");
  await page.getByLabel("Repita a senha").fill("1234");
  await expect(page.getByText("As duas senhas não batem.")).toBeVisible();
  expect(await page.locator(".acoes").boundingBox()).toEqual(semAviso);
  await page.getByLabel("Repita a senha").fill("12345678");
  await page.getByRole("button", { name: "Criar a conta" }).click();

  await expect(page.getByRole("button", { name: "Reiniciar agora" })).toBeEnabled();
  await estadosNaoMovem(page);
});

test("Preparar, a que trabalha sozinha: o nome, a falha e a resposta do Tenancy não movem nada", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  const naPergunta = { ...PREPARAR.respostas, comecar: { ...(PREPARAR.respostas.comecar as object), passo: "dono", papel: "autonoma", registro: "aprovado", nome: "novasce-autonoma-3f2a", conta: null } };
  const lugares = () => page.evaluate(() => [".campos", ".sobre-ela", ".aviso-erro", ".acoes", ".acoes .nv-botao"].map((s) => { const r = document.querySelector(s)!.getBoundingClientRect(); return [s, r.x, r.y, r.width, r.height]; }));
  const visto: unknown[] = [];
  for (const [cuida, frase] of [
    [{ tipo: "pessoa", nome: "Ana Exemplo" }, "Ana Exemplo. Se ela sumir, quem cuida das máquinas no Tenancy recebe o aviso."],
    [{ tipo: "ninguem" }, "em Máquinas. Se ela sumir, quem cuida das máquinas no Tenancy recebe o aviso."],
    [{ tipo: "sem-rede" }, "sem internet"],
  ] as const) {
    await page.addInitScript(tauri, { rotulo: "main", respostas: { ...naPergunta, quem_cuida: { cuida, noTenancy: null } } });
    await page.goto("http://localhost:4312/");
    await expect(page.getByText(frase)).toBeVisible();
    visto.push(await lugares());
  }
  for (const v of visto) expect(v).toEqual(visto[0]);
  await page.getByLabel("Nome dela").fill("Oficina");
  await estadosNaoMovem(page);
  expect(await lugares()).toEqual(visto[0]);
});

/** O tamanho da janela da voz vem do app: mudou lá, o teste mede no tamanho novo. */
const raiz = new URL("../../", import.meta.url).pathname;
const VOZ = (({ width, height }) => ({ width, height }))(JSON.parse(readFileSync(`${raiz}apps/voz/src-tauri/tauri.conf.json`, "utf8")).app.windows[0]);
/** As frases saem do Rust: frase nova ou mais comprida entra no teste sozinha. */
const MENSAGENS_DA_VOZ = [...new Set(["whisper.rs", "escrever.rs"].flatMap((f) => {
  const [, corpo] = readFileSync(`${raiz}rust/crates/novasce-voz/src/${f}`, "utf8").match(/pub fn texto\(&self\) -> &str \{([\s\S]*?)\n {4}\}/)!;
  return [...corpo.matchAll(/"([^"]+)"/g)].map((m) => m[1]);
}))];

const LETRA = readFileSync(`${raiz}system_files/usr/share/fonts/novasce-cara-nova/InterTight[wght].ttf`).toString("base64");
for (const [nome, css] of [
  ["letra normal", ""],
  ["letra a 1,25", ".pilula { font-size: 20px !important; }"],
  ["tela a 1,25", "html { zoom: 1.25; }"],
] as const)
  test(`Voz, ${nome}: as mensagens de erro aparecem inteiras e o painel não pula`, async ({ page }) => {
    expect(MENSAGENS_DA_VOZ).toHaveLength(5);
    await page.setViewportSize(VOZ);
    await page.addInitScript(tauri, { rotulo: "painel", respostas: { movimento: 1 } });
    await page.goto("http://localhost:4313/");
    await page.addStyleTag({ content: `@font-face { font-family: "Inter Tight"; src: url(data:font/ttf;base64,${LETRA}); font-weight: 100 900; } ${css}` });
    await emitir(page, "voz://estado", { fase: "segurando", nivel: 0, mensagem: null });
    await page.evaluate(() => document.fonts.load('16px "Inter Tight"'));
    const pilula = page.locator(".pilula");
    const antes = await pilula.boundingBox();
    for (const mensagem of MENSAGENS_DA_VOZ) {
      await emitir(page, "voz://estado", { fase: "erro", nivel: 0, mensagem });
      await expect(page.getByText(mensagem, { exact: true })).toBeVisible();
      expect(await pilula.boundingBox()).toEqual(antes);
      const medida = await page.evaluate(() => {
        const dentro = (a: DOMRect, b: DOMRect) => a.left >= b.left && a.right <= b.right && a.top >= b.top && a.bottom <= b.bottom;
        const texto = document.querySelector(".pilula .texto")!;
        const r = document.createRange();
        r.selectNodeContents(texto);
        const caixa = document.querySelector(".pilula")!.getBoundingClientRect();
        const barras = document.querySelector(".barras")!.getBoundingClientRect();
        const letras = r.getBoundingClientRect();
        const janela = new DOMRect(0, 0, window.innerWidth, window.innerHeight);
        return { naPilula: dentro(letras, caixa), naJanela: dentro(caixa, janela), longeDasBarras: letras.right <= barras.left, reticencias: getComputedStyle(texto).textOverflow };
      });
      expect(medida).toEqual({ naPilula: true, naJanela: true, longeDasBarras: true, reticencias: "clip" });
    }
  });

test("Voz: o texto e o nível mudam, a pílula e o lugar das barras não", async ({ page }) => {
  await page.setViewportSize(VOZ);
  await page.addInitScript(tauri, { rotulo: "painel", respostas: { movimento: 1 } });
  await page.goto("http://localhost:4313/");
  await expect(page.locator(".pilula")).toBeVisible();
  const lugares = () => Promise.all([".pilula", ".pilula .ponto", ".pilula .texto", ".barras"].map((s) => page.locator(s).boundingBox()));
  // Antes da primeira fala a janela fica escondida: a medida começa com ela na tela.
  await emitir(page, "voz://estado", { fase: "segurando", nivel: 0, mensagem: null });
  await expect(page.locator(".pilula .texto")).not.toBeEmpty();
  const antes = await lugares();
  for (const [fase, nivel, mensagem] of [["segurando", 0.9, null], ["maos-livres", 0.2, null], ["escrevendo", 0, null], ["erro", 0, "O texto está copiado. Cole com Ctrl+V."]]) {
    await emitir(page, "voz://estado", { fase, nivel, mensagem });
    await expect(page.locator(".pilula .texto")).not.toBeEmpty();
    expect(await lugares()).toEqual(antes);
  }
});

test("a frequência descansa e não acorda com a digitação", async ({ page }) => {
  await page.goto("http://localhost:4311/?modo=pedir");
  const onda = page.locator(".nv-frequencia canvas");
  await expect(onda).toHaveCount(1);
  await expect(onda).toHaveAttribute("data-estado", /descansando|sem-desenho/, { timeout: 12_000 });
  const lugar = await onda.boundingBox();
  await page.evaluate(() => {
    const c = document.querySelector(".nv-frequencia canvas")!;
    new MutationObserver(() => { document.body.dataset.mexeu = c.getAttribute("data-estado") ?? ""; }).observe(c, { attributes: true, attributeFilter: ["data-estado"] });
  });
  await page.getByLabel("O que aconteceu?").pressSequentially("A impressora parou.");
  expect(await page.evaluate(() => document.body.dataset.mexeu ?? "parada")).toBe("parada");
  expect(await onda.boundingBox()).toEqual(lugar);
});
