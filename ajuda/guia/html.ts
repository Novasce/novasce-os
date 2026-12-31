import { cores } from "../../ui/src/tokens";
import { GUIAS, PALAVRAS, SECOES_DO_GUIA, guiaPorId } from "../index";
import type { Guia } from "../tipos";

export type OpcoesGuia = { versao: string; data: string; catavento: string; /** O programa da frequência (`onda.ts`), já montado. */ onda?: string };

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export function recusarTravessao(texto: string): string {
  if (texto.includes("\u2014")) throw new Error("O Guia tem travessão. Troque por ponto, vírgula ou dois-pontos.");
  return texto;
}

/** Título da casa: a última palavra em Instrument Serif itálico, com a pontuação fora dela. */
function titulo(texto: string): string {
  const [, antes, palavra, depois] = texto.match(/^(.*?)([\p{L}\p{N}]+)([^\p{L}\p{N}]*)$/u) ?? ["", texto, "", ""];
  return palavra ? `${esc(antes)}<em>${esc(palavra)}</em>${esc(depois)}` : esc(texto);
}

function rotulo(g: Guia): string {
  return g.rotuloNoGuia ?? g.titulo;
}

function secao(g: Guia): string {
  const passos = g.passos
    .map(
      (p) => `<div class="passo"><b>${esc(p.titulo)}</b>
<div class="regua"><div><span class="etq">O que fazer</span><p>${esc(p.oQueFazer)}</p></div><div><span class="etq">Onde clicar</span><p>${esc(p.ondeClicar)}</p></div><div><span class="etq">O que deve aparecer</span><p>${esc(p.oQueDeveAparecer)}</p></div></div>
${p.exemplo ? `<div class="exemplo">${esc(p.exemplo)}. Exemplo, dados fictícios</div>` : ""}</div>`,
    )
    .join("\n");
  const problemas = g.problemas?.length
    ? `<table><thead><tr><th>O que aparece</th><th>O que fazer</th></tr></thead><tbody>${g.problemas.map((p) => `<tr><td>${esc(p.oQueAparece)}</td><td>${esc(p.oQueFazer)}</td></tr>`).join("")}</tbody></table>`
    : "";
  return `<section><h2 id="${g.id}">${titulo(rotulo(g))}</h2><p class="resumo">${esc(g.resumo)}</p>${passos}${problemas}</section>`;
}

export function gerarHtml(o: OpcoesGuia): string {
  const guias = SECOES_DO_GUIA.map((id) => guiaPorId(id)!).filter(Boolean);
  const nav = guias.map((g) => `<a href="#${g.id}">${esc(rotulo(g))}</a>`).join("");
  const palavras = PALAVRAS.map((p) => `<span><b>${esc(p.termo)}</b>: ${esc(p.definicao)}</span>`).join("");
  const html = `<!doctype html>
<html lang="pt-BR"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Guia do Novasce OS ${esc(o.versao)}</title>
<style>
:root{color-scheme:light;--papel:${cores.branco};--tinta:${cores.preto};--tinta2:${cores.chumbo};--verde:${cores.verde};--linha:${cores.chumbo20};--suave:${cores.superficie};--letra:"Inter Tight",Inter,"Helvetica Neue",Arial,sans-serif;--destaque:"Instrument Serif",Georgia,serif}
*{box-sizing:border-box}body{margin:0;background:var(--papel);color:var(--tinta);font:400 16px/1.5 var(--letra)}
b,th{font-weight:400;color:var(--tinta)}
header{min-height:64px;display:flex;align-items:center;gap:12px;padding:14px 36px}
header svg{width:24px;height:24px;color:var(--verde)}
h1{font-size:18px;font-weight:400;letter-spacing:-.025em;margin:0}
em{font-family:var(--destaque);font-style:italic;font-size:1.06em;letter-spacing:-.02em;line-height:0}
.etq{font-size:14px;line-height:1.3;color:var(--tinta2)}
header .etq{margin-left:auto}
.onda{height:150px;border-bottom:1px solid var(--linha);overflow:hidden}.onda canvas{display:block;width:100%;height:100%}
.corpo{display:grid;grid-template-columns:270px minmax(0,1fr)}
nav{border-right:1px solid var(--linha);padding:26px 28px 26px 36px;display:flex;flex-direction:column;gap:9px;font-size:14px;line-height:1.4;color:var(--tinta2)}
nav .etq{color:var(--verde)}nav a+.etq,nav span+.etq{margin-top:10px}
nav a{color:var(--tinta);text-decoration:none}nav a:hover{color:var(--verde)}nav a:focus-visible{outline:2px solid var(--verde);outline-offset:3px}
main{padding:0 40px 32px;max-width:980px}h2{font-size:34px;font-weight:400;line-height:1.06;letter-spacing:-.035em;margin:44px 0 8px}.resumo{color:var(--tinta2);font-size:17px;margin:0 0 16px}
.passo{border-top:1px solid var(--linha);padding:18px 0 20px;display:flex;flex-direction:column;gap:12px}
.passo>b{font-size:19px;line-height:1.2;letter-spacing:-.025em}
.regua{display:grid;grid-template-columns:repeat(3,1fr);gap:18px;font-size:15px;color:var(--tinta2)}.regua p{margin:4px 0 0}.regua .etq{color:var(--verde)}
.exemplo{min-height:120px;border:1px solid var(--linha);display:grid;place-items:center;padding:12px;font-size:14px;color:var(--tinta2);background:var(--suave)}
table{border-collapse:collapse;width:100%;font-size:15px;color:var(--tinta2)}th,td{border-bottom:1px solid var(--linha);padding:11px 14px 11px 0;text-align:left;vertical-align:top}th{color:var(--verde)}
footer{margin-top:36px;font-size:14px;color:var(--tinta2);border-top:1px solid var(--linha);padding-top:12px}
@media print{@page{size:A4;margin:14mm}.onda,nav{display:none}.corpo{display:block}main{padding:0}.passo{break-inside:avoid}h2{break-after:avoid}}
@media (max-width:720px){header{padding:14px 16px;flex-wrap:wrap}header .etq{margin-left:0}.corpo{grid-template-columns:minmax(0,1fr)}nav{border-right:0;border-bottom:1px solid var(--linha);padding:20px 16px}.regua{grid-template-columns:1fr}main{padding:0 16px 24px}}
</style></head><body>
<header>${o.catavento}<h1>Guia do Novasce OS</h1><span class="etq">${esc(o.versao)}, ${esc(o.data)}, Material do time</span></header>
<div class="onda" aria-hidden="true"><canvas></canvas></div>
<div class="corpo"><nav><span class="etq">Palavras deste guia</span>${palavras}<span class="etq">Neste guia</span>${nav}</nav>
<main>${guias.map(secao).join("\n")}
<footer>Algo não bateu? Pedir ajuda, dizendo a seção. Versão publicada não muda: correção vira versão nova.</footer></main></div>
${o.onda ? `<script>${o.onda.replace(/<\/script/gi, "<\\/script")}</script>` : ""}
</body></html>`;
  return recusarTravessao(html);
}

export { GUIAS };
