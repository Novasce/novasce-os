import { expect, test, type Page } from "@playwright/test";

/** O Começar com a ponte falsa: `tela` escolhe onde abre, `falha` derruba a primeira tentativa, `parado` nunca aprova. */
const abrir = (page: Page, busca: string) => page.goto(`http://localhost:4310/?${busca}`);
const botao = (page: Page, name: string | RegExp) => page.getByRole("button", { name });

/** A moldura: o alto, as marcas, o título, o estado, os botões e a ficha. */
const MOLDURA = [".topo", ".marcas", ".titulo-passo", ".passo-meio", ".passo-status", ".acoes", ".acoes .nv-botao--primario", ".lado"];
const moldura = (page: Page) =>
  page.evaluate((seletores) => seletores.map((s) => { const r = document.querySelector(s)!.getBoundingClientRect(); return `${s} ${r.x} ${r.y} ${s === ".titulo-passo" ? "" : r.width} ${r.height}`; }), MOLDURA);
/** Nada passa da caixa onde está: o que não cabe viraria rolagem no primeiro dia. */
const sobras = (page: Page) =>
  page.evaluate(() => [...document.querySelectorAll(".passo-meio, .passo-status, .lado, .boas-corpo, .grupo, .opcao, .opcao-texto")].filter((e) => e.scrollHeight > e.clientHeight + 1 || e.scrollWidth > e.clientWidth + 1).map((e) => e.className));

test("passo 1: do código chegando ao Continuar, nada sai do lugar", async ({ page }) => {
  await abrir(page, "tela=passo1");
  await expect(page.getByText("Pedindo um código ao Tenancy.")).toBeVisible();
  const antes = await moldura(page);
  await expect(page.getByText("Esperando você aprovar no navegador.")).toBeVisible();
  expect(await moldura(page)).toEqual(antes);
  await expect(page.getByText("Feito. Oi, Luan.")).toBeVisible();
  expect(await moldura(page)).toEqual(antes);
});

test("do passo 1 ao fim só pelo botão principal, com a mesma moldura em cada frase de estado", async ({ page }) => {
  // Cada frase de estado que passa pela tela, com a moldura daquele instante: nenhuma escapa por ser rápida.
  await page.addInitScript((seletores) => {
    const visto: [string, string][] = [];
    Object.assign(window, { visto });
    new MutationObserver(() => {
      const texto = document.querySelector(".passo-status")?.textContent;
      if (!texto || visto.at(-1)?.[0] === texto) return;
      visto.push([texto, seletores.map((s) => { const r = document.querySelector(s)!.getBoundingClientRect(); return `${s} ${r.x} ${r.y} ${r.width} ${r.height}`; }).join()]);
    }).observe(document, { subtree: true, childList: true, characterData: true });
  }, MOLDURA.filter((s) => s !== ".titulo-passo"));
  await abrir(page, "tela=passo1");
  const principal = page.locator(".acoes .nv-botao--primario");
  await botao(page, "Continuar").click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Qual IA você já assina?");
  await botao(page, /^Claude/).click();
  await botao(page, /^Codex/).click();
  await principal.click();
  await botao(page, "Continuar").click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("O seu brain");
  await principal.click();
  await botao(page, "Continuar").click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Pronto. É sua.");

  const visto = await page.evaluate(() => (window as unknown as { visto: [string, string][] }).visto);
  expect(visto.map(([t]) => t)).toEqual([
    "Pedindo um código ao Tenancy.",
    "Esperando você aprovar no navegador.",
    expect.stringMatching(/^Feito\./),
    ...(visto.some(([t]) => t === "Feito.") ? ["Feito. Oi, Luan."] : []),
    "Marque a que você já assina. Pode ser mais de uma.",
    "O botão instala o Claude e abre o login no navegador.",
    "O botão instala uma por vez (Claude e Codex) e abre o login de cada uma.",
    "1 de 2: Claude. Baixando e instalando.",
    "2 de 2: Codex. Baixando e instalando.",
    "Feito. Entre com a sua conta no navegador que abriu: Claude e Codex.",
    "O navegador abre com um código. Você confere e aprova, sem digitar senha aqui.",
    "1 de 3: pedindo um código ao GitHub.",
    "1 de 3: esperando você aprovar no navegador.",
    "2 de 3: criando o seu brain no GitHub e trazendo para cá.",
    "3 de 3: trazendo o Studio.",
    "Feito. As suas notas estão na pasta Brain, e os espaços, na pasta Espaços.",
  ]);
  expect(new Set(visto.map(([, m]) => m)).size).toBe(1);
});

for (const [falha, busca, comecar, frase, denovo, depois] of [
  ["sem rede", "tela=passo1&falha=rede", null, /O código continua valendo/, null, "Feito. Oi, Luan."],
  ["código vencido", "tela=passo1&falha=vencido", null, "O código venceu ou já foi usado. Peça outro.", "Pedir outro código", "Feito. Oi, Luan."],
  ["instalação que não terminou", "tela=passo2&falha=instalacao", "Instalar e entrar", /O Codex não terminou de instalar/, "Tentar de novo", /^Feito\. Entre com a sua conta/],
  ["a internet cai ao instalar", "tela=passo2&falha=rede", "Instalar e entrar", /A internet caiu e o Codex não terminou de instalar.*Continua sozinho quando ela voltar\./, null, /^Feito\. Entre com a sua conta/],
  ["GitHub recusado", "tela=passo3&falha=github", "Conectar o GitHub e criar", /A conexão foi recusada no GitHub/, "Pedir outro código", /^Feito\. As suas notas/],
  ["espaço sem acesso", "tela=passo3&falha=espacos", "Conectar o GitHub e criar", /O Studio não veio/, "Tentar de novo", /^Feito\. As suas notas/],
] as const)
  test(`falha, ${falha}: a frase cabe, nada se move, e tentar de novo termina`, async ({ page }) => {
    await abrir(page, busca);
    if (comecar === "Instalar e entrar") await botao(page, /^Codex/).click();
    if (comecar) await botao(page, comecar).click();
    else await expect(page.getByText("ABCD-EFGH")).toBeVisible();
    const antes = await moldura(page);
    await expect(page.getByText(frase)).toBeVisible();
    expect(await moldura(page)).toEqual(antes);
    expect(await sobras(page)).toEqual([]);
    if (denovo) await botao(page, denovo).click();
    await expect(page.getByText(depois)).toBeVisible();
    expect(await moldura(page)).toEqual(antes);
  });

test("no fim, ligar e trocar a ficha não mexem na lista, na janela menor também", async ({ page }) => {
  await page.setViewportSize({ width: 960, height: 560 });
  await abrir(page, "tela=fim");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  const lista = () => page.evaluate(() => [...document.querySelectorAll(".opcao, .opcao button, .manha, .acoes")].map((e) => { const r = e.getBoundingClientRect(); return `${r.x} ${r.y} ${r.width} ${r.height}`; }));
  const antes = await lista();
  await botao(page, "Ligar: Documentos na nuvem").click();
  await expect(page.getByText("Ligado.")).toBeVisible();
  expect(await lista()).toEqual(antes);
  await botao(page, "Ligar: A IA dentro do Tenancy").click();
  await expect(page.getByLabel("Chave de IA do Tenancy")).toBeVisible();
  expect(await lista()).toEqual(antes);
  await botao(page, "Ficha: Falar em vez de digitar").click();
  expect(await lista()).toEqual(antes);
});

for (const busca of ["tela=boas-vindas", "nova=antes", "tela=passo1&parado=1", "tela=passo2", "tela=passo3", "tela=de-volta", "tela=de-volta&rede=fora"])
  test(`cabe na janela menor, ${busca}`, async ({ page }) => {
    await page.setViewportSize({ width: 960, height: 560 });
    await abrir(page, busca);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    expect(await sobras(page)).toEqual([]);
  });

test("mostrar o comando por trás troca o conteúdo no mesmo lugar", async ({ page }) => {
  await abrir(page, "tela=passo1&parado=1");
  const ficha = page.locator(".ficha").first();
  const antes = await ficha.boundingBox();
  await botao(page, "Mostrar o comando por trás").click();
  expect(await ficha.boundingBox()).toEqual(antes);
});
