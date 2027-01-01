import { expect, test, type Locator, type Page } from "@playwright/test";

const caixa = async (l: Locator) => {
  const b = await l.boundingBox();
  if (!b) throw new Error("elemento sem caixa");
  return b;
};

const AJUDA = "http://localhost:4311/";
const lugares = (page: Page, ...seletores: string[]) => Promise.all(seletores.map((s) => caixa(page.locator(s).first())));

async function escrever(page: Page, busca: string) {
  await page.goto(`${AJUDA}?modo=pedir&${busca}`);
  await expect(page.getByText(/^Vai junto/)).toBeVisible();
  await page.getByLabel("O que aconteceu?").fill("Travou.");
}

test("Pedir ajuda: mandando e o erro aparecem no espaço reservado", async ({ page }) => {
  await escrever(page, "resultado=recusado&demora=400");
  const partes = [".caixa-texto", ".retrato", ".vai-junto", ".acoes-pedir", ".acoes-pedir .nv-botao", ".onda-central"];
  const antes = await lugares(page, ...partes);
  await page.getByRole("button", { name: "Mandar" }).click();
  await expect(page.getByText("Mandando para a Novasce")).toBeVisible();
  expect(await lugares(page, ...partes)).toEqual(antes);
  await expect(page.getByText(/O pedido não entrou/)).toBeVisible();
  expect(await lugares(page, ...partes)).toEqual(antes);
});

test("Pedir ajuda: o retrato aparece inteiro, e tirar ou pôr de volta não mexe em nada", async ({ page }) => {
  await escrever(page, "");
  const partes = [".moldura", ".retrato-texto", ".acoes-retrato .nv-botao:first-child", ".acoes-retrato .nv-botao:last-child", ".vai-junto", ".acoes-pedir"];
  const antes = await lugares(page, ...partes);
  await expect(page.locator(".moldura img")).toHaveCSS("object-fit", "contain");
  await page.getByRole("button", { name: "Tirar" }).click();
  await expect(page.locator(".moldura img")).toHaveCount(0);
  expect(await lugares(page, ...partes)).toEqual(antes);
  await page.getByRole("button", { name: "Pôr de volta" }).click();
  await expect(page.locator(".moldura img")).toBeVisible();
  expect(await lugares(page, ...partes)).toEqual(antes);
});

test("Pedir ajuda: tudo cabe na menor janela, sem rolar", async ({ page }) => {
  await page.setViewportSize({ width: 960, height: 560 });
  await escrever(page, "");
  const sobra = await page.locator(".palco").evaluate((e) => e.scrollHeight - e.clientHeight);
  expect(sobra).toBeLessThanOrEqual(0);
});

test("Pedir ajuda: o Tentar agora sem conexão avisa na linha reservada, sem mexer em nada", async ({ page }) => {
  await escrever(page, "resultado=guardado");
  await page.getByRole("button", { name: "Mandar" }).click();
  await expect(page.getByRole("heading", { name: "Ficou guardado" })).toBeVisible();
  const partes = [".recibo .resumo", ".recibo .status", ".acoes-pedir", ".acoes-pedir .nv-botao:last-child"];
  const antes = await lugares(page, ...partes);
  await page.getByRole("button", { name: "Tentar agora" }).click();
  await expect(page.getByText(/Ainda não saiu/)).toBeVisible();
  expect(await lugares(page, ...partes)).toEqual(antes);
});

test("Meus pedidos: a resposta que não saiu avisa na linha reservada; a que saiu muda o estado", async ({ page }) => {
  await page.goto(`${AJUDA}?rede=fora`);
  await page.getByRole("button", { name: "Meus pedidos" }).click();
  await expect(page.getByText("Isso resolveu?")).toBeVisible();
  const cartoes = page.locator(".pedido");
  const medir = async () => Promise.all((await cartoes.all()).map(caixa));
  const antes = await medir();
  await page.getByRole("button", { name: "Ainda não" }).click();
  await expect(page.getByText(/A sua resposta sai quando ela voltar/)).toBeVisible();
  expect(await medir()).toEqual(antes);
  await page.goto(AJUDA);
  await page.getByRole("button", { name: "Meus pedidos" }).click();
  await page.getByRole("button", { name: "Resolveu" }).click();
  await expect(page.getByText("Isso resolveu?")).toHaveCount(0);
  await expect(page.locator('.pedido[data-estado="resolvido"]')).toHaveCount(2);
});

test("A internet volta: o recibo e a lista mudam sozinhos, sem mexer em nada", async ({ page }) => {
  await escrever(page, "resultado=guardado&volta=3000");
  await page.getByRole("button", { name: "Mandar" }).click();
  await expect(page.getByText("Sem internet", { exact: true })).toBeVisible();
  const partes = [".recibo .resumo", ".recibo .status", ".acoes-pedir", ".onda-central"];
  const antes = await lugares(page, ...partes);
  await expect(page.getByRole("heading", { name: "Chegou na Novasce." })).toBeVisible({ timeout: 8000 });
  await expect(page.getByText("Sem internet", { exact: true })).toHaveCount(0);
  expect(await lugares(page, ...partes)).toEqual(antes);
});

test("Central: trocar de parte ou abrir um guia não mexe na coluna da esquerda nem rola a página", async ({ page }) => {
  await page.goto(`${AJUDA}?tela=comecar`);
  const partes = [".lado", ".busca", ".partes", ".atalhos", ".onda-central", ".palco"];
  const antes = await lugares(page, ...partes);
  for (const nome of ["Meus pedidos", "Pedir ajuda", "Guias", "Primeiro dia"]) {
    await page.getByRole("button", { name: nome, exact: true }).click();
    expect(await lugares(page, ...partes)).toEqual(antes);
    expect(await page.evaluate(() => window.scrollY)).toBe(0);
  }
  await expect(page.getByRole("button", { name: "Voltar" })).toBeVisible();
});

for (const [caso, busca, frase] of [
  ["instala", "demora=400", "Instalado, só na sua conta."],
  ["sem espaço", "demora=400&falha=espaco", /^Falta espaço para o Thunderbird/],
  ["a internet cai", "demora=400&falha=rede", /^A internet caiu antes de o Thunderbird/],
] as const)
  test(`Loja, ${caso}: a palavra e a frase trocam sem mexer em linha nenhuma, também na janela menor`, async ({ page }) => {
    await page.setViewportSize({ width: 960, height: 560 });
    await page.goto(`http://localhost:4311/?modo=loja&${busca}`);
    const medidas = () => page.locator(".aplicativo, .aplicativo .nv-botao, .pe-da-loja .nv-botao").evaluateAll((l) => l.map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; }));
    const instalar = page.getByRole("button", { name: "Instalar: Thunderbird" });
    await expect(instalar).toBeVisible();
    const antes = await medidas();
    await instalar.click();
    await expect(page.getByRole("button", { name: "Instalando: Thunderbird" })).toBeVisible();
    expect(await medidas()).toEqual(antes);
    await expect(page.getByText(frase)).toBeVisible();
    expect(await medidas()).toEqual(antes);
  });
