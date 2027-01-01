import { expect, test } from "@playwright/test";

const ABRE = "http://localhost:4315/";
const CENAS = ["salvo", "duas", "subindo", "sem-rede", "senha", "nao-sei", "vazio", "sem-pasta", "mil", "carregando", "erro"];

test("Nuvem: título, lista e linha de baixo ficam no mesmo lugar em todo estado e na pergunta", async ({ page }) => {
  let visto: unknown;
  for (const q of [...CENAS.map((c) => `cena=${c}`), "cena=duas&nota=sim", "cena=tres&nota=sim", "cena=imagem&nota=sim"]) {
    await page.goto(`${ABRE}?${q}`);
    if (q.endsWith("carregando")) await expect(page.locator(".esqueleto").first()).toBeVisible();
    else await expect(page.locator(".parte[aria-busy=false]")).toBeVisible();
    const agora = await page.evaluate(() => [".partes", ".onda", ".topo", ".conteudo", ".pe"].map((x) => { const r = document.querySelector(x)!.getBoundingClientRect(); return [x, r.x, r.y, r.width, r.height]; }));
    visto ??= agora;
    expect(agora, q).toEqual(visto);
    expect(await page.evaluate(() => [document.documentElement.scrollHeight - innerHeight, document.documentElement.scrollWidth - innerWidth]), q).toEqual([0, 0]);
  }
});

test("Nuvem: escolher não mexe em nada até a resposta, nem quando a nota mudou", async ({ page }) => {
  await page.goto(`${ABRE}?cena=duas&nota=sim&falha=mudou`);
  const fica = page.getByRole("button", { name: "Fica a do celular" });
  await expect(fica).toBeVisible();
  const lugares = () => page.evaluate(() => [...document.querySelectorAll(".versao, .versao button, .as-duas, .as-duas button, .pe")].map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; }));
  const antes = await lugares();
  await fica.click();
  await expect(fica).toHaveText("Guardando");
  expect(await lugares()).toEqual(antes);
  await expect(page.getByText(/mudou agora há pouco/)).toBeVisible();
  expect(await lugares()).toEqual(antes);
  await fica.click();
  await expect(page.getByText("Pronto. Ficou a do celular. A outra continua no histórico do brain.")).toBeVisible();
  await expect(page.getByText("Duas versões")).toHaveCount(0);
});

test("Nuvem: na janela menor, as três versões e o As três cabem sem rolar", async ({ page }) => {
  await page.setViewportSize({ width: 860, height: 480 });
  for (const cena of ["duas", "tres", "imagem"]) {
    await page.goto(`${ABRE}?cena=${cena}&nota=sim`);
    await expect(page.locator(".as-duas")).toBeVisible();
    expect(await page.evaluate(() => { const c = document.querySelector(".conteudo")!; return [c.scrollHeight - c.clientHeight, c.scrollWidth - c.clientWidth]; }), cena).toEqual([0, 0]);
  }
});

test("Nuvem: mil notas aparecem e rolam sem travar", async ({ page }) => {
  await page.goto(`${ABRE}?cena=salvo`);
  await expect(page.locator("li.linha").first()).toBeVisible();
  // O maior tempo em que a janela ficou sem responder, do começo da leitura até depois de rolar tudo.
  await page.addInitScript(() => {
    Object.assign(window, { pior: 0 });
    new PerformanceObserver((l) => { for (const e of l.getEntries()) Object.assign(window, { pior: Math.max((window as never as { pior: number }).pior, e.duration) }); }).observe({ type: "longtask", buffered: true });
  });
  await page.goto(`${ABRE}?cena=mil`);
  await expect(page.locator("li.linha").first()).toBeVisible();
  expect(await page.locator("li.linha").count()).toBe(1000);
  for (let n = 0; n < 10; n += 1) {
    await page.evaluate((k) => { const c = document.querySelector(".conteudo")!; c.scrollTop = (c.scrollHeight * k) / 10; }, n + 1);
    await page.waitForTimeout(60);
  }
  await expect(page.getByRole("button", { name: /exemplo 1000/ })).toBeInViewport();
  const pior = await page.evaluate(() => (window as never as { pior: number }).pior);
  console.log(`mil notas: a janela ficou no máximo ${Math.round(pior)} ms sem responder`);
  expect(pior).toBeLessThan(500);
});
