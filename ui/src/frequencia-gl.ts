import { cores } from "./tokens";

/**
 * O desenho da frequência em WebGL2: três feixes de fios feitos de pontos bem pequenos. É a mesma
 * conta do fundo da mesa (fita.vert e fita.frag), com a escala presa ao ponto e não à altura: num
 * lugar pequeno a onda encolhe e o ponto continua do mesmo tamanho.
 */
export type Pintor = { pintar: (t: number) => void; soltar: () => void };

const VERTICE = `#version 300 es
precision highp float;
in vec2 uv; out float vX; out float vS; out float vZ;
uniform float t; uniform vec2 lado; uniform float tam; uniform float volta;
uniform vec4 forma; uniform vec3 kk; uniform vec3 vv; uniform vec3 pp; uniform vec3 qq;
const float T = 6.2831853;
void main() {
  float x = uv.x * lado.x, s = uv.y * 2. - 1., th = T * t / 240., n = x / volta;
  float m = dot(pp, sin(T * kk * n - vv * th + qq + s * vec3(.34, .5, .7)));
  float giro = T * .62 * n - 3. * th + forma.w * 2.1, l = sin(T * .41 * n - 2. * th + forma.w);
  l = .42 + .58 * l * l;
  float y = tam * (forma.x + forma.y * .85 * (.8 + .2 * sin(2. * th + forma.w * 3.)) * m)
          + tam * forma.z * l * (s * cos(giro) + .34 * sin(giro) * (2. * s * s - 1.));
  float R = lado.y * .47;
  y = lado.y * .5 + y / sqrt(1. + y * y / (R * R));
  vX = x; vS = s; vZ = s * sin(giro);
  gl_Position = vec4(uv.x * 2. - 1., 1. - y / lado.y * 2., 0., 1.);
}`;

const PONTOS = `#version 300 es
precision highp float;
in float vX; in float vS; in float vZ; out vec4 o;
uniform float t; uniform float px; uniform float fios; uniform float sentido; uniform vec3 cor;
void main() {
  float a = (vS * .5 + .5) * fios, d = max(fwidth(a), 1e-4), perto = .5 + .5 * vZ, tam = mix(1.05, 1.6, perto) * px;
  float tinta = mix(.3, .86, perto) * (1. - .35 * smoothstep(.75, 1., abs(vS)));
  float fio = floor(a), lx = vX / 4. + fract(fio * .6180339887) + t * .9 * sentido;
  float dy = abs(fract(a) - .5) / d, dx = abs(fract(lx) - .5) * 4. * px;
  float ponto = clamp(tam * .5 + .5 - dy, 0., 1.) * clamp(tam * .5 + .5 - dx, 0., 1.) * min(1., tam) * tinta;
  float denso = 1. - pow(1. - tinta * min(1., tam / (4. * px)), d * max(1., tam)); // fios colados: a tinta soma
  float c = mix(ponto, denso, smoothstep(.6, 1.3, d));
  o = vec4(cor * c, c);
}`;

const FEIXES = [
  { forma: [-14, 150, 74, 0], v: [-7, 4, 5], p: [0.98, 0.5, 0.2], q: [2.639, 4.211, 4.282], sentido: 1 },
  { forma: [6, 138, 80, 1.4], v: [-6, 5, -4], p: [0.95, 0.5, 0.22], q: [5.4, 1.2, 0.6], sentido: -1 },
  { forma: [14, 128, 92, 2.7], v: [-8, -5, 4], p: [0.9, 0.55, 0.2], q: [0.75, 2.9, 2.2], sentido: 1 },
];
const COLUNAS = 160;
const FAIXAS = 20;

const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
const TINTAS = [cores.verde, cores.verde, cores.preto, cores.chumbo70].map(rgb);

/** Cada feixe troca de cor devagar, sem corte. */
function corDoFeixe(t: number, fase: number): number[] {
  const p = (t / 7.5 + fase) % 4;
  const i = Math.floor(p);
  const f = p - i;
  const k = f * f * (3 - 2 * f);
  return TINTAS[i].map((a, j) => a + (TINTAS[(i + 1) % 4][j] - a) * k);
}

function malha(): Float32Array {
  const pontos: number[] = [];
  for (let c = 0; c < COLUNAS; c += 1)
    for (let f = 0; f < FAIXAS; f += 1) {
      const [a, b, x, y] = [c / COLUNAS, (c + 1) / COLUNAS, f / FAIXAS, (f + 1) / FAIXAS];
      pontos.push(a, x, b, x, a, y, a, y, b, x, b, y);
    }
  return new Float32Array(pontos);
}

export function criarPintor(canvas: HTMLCanvasElement): Pintor | null {
  if (typeof WebGL2RenderingContext === "undefined") return null;
  const gl = canvas.getContext("webgl2", { alpha: true, antialias: false, depth: false, powerPreference: "low-power" });
  const programa = gl?.createProgram();
  if (!gl || !programa) return null;
  for (const [tipo, fonte] of [[gl.VERTEX_SHADER, VERTICE], [gl.FRAGMENT_SHADER, PONTOS]] as const) {
    const s = gl.createShader(tipo);
    if (!s) return null;
    gl.shaderSource(s, fonte);
    gl.compileShader(s);
    gl.attachShader(programa, s);
    gl.deleteShader(s);
  }
  gl.bindAttribLocation(programa, 0, "uv");
  gl.linkProgram(programa);
  if (!gl.getProgramParameter(programa, gl.LINK_STATUS)) return null;

  const pontos = malha();
  const guarda = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, guarda);
  gl.bufferData(gl.ARRAY_BUFFER, pontos, gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  const u = (nome: string) => gl.getUniformLocation(programa, nome);
  const l = Object.fromEntries(["t", "lado", "tam", "volta", "forma", "kk", "vv", "pp", "qq", "px", "fios", "sentido", "cor"].map((n) => [n, u(n)]));

  return {
    pintar(t) {
      const [w, h] = [canvas.clientWidth, canvas.clientHeight];
      if (w < 8 || h < 8) return;
      const px = Math.min(window.devicePixelRatio || 1, 2);
      const [largura, altura] = [Math.round(w * px), Math.round(h * px)];
      if (canvas.width !== largura) canvas.width = largura;
      if (canvas.height !== altura) canvas.height = altura;
      gl.viewport(0, 0, largura, altura);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.useProgram(programa);
      // A onda cabe na altura; a volta e a conta de fios seguem o tamanho dela.
      const tam = Math.min(0.85, h / 330);
      gl.uniform1f(l.t, t);
      gl.uniform2f(l.lado, w, h);
      gl.uniform1f(l.tam, tam);
      gl.uniform1f(l.volta, Math.max(620, 1920 * tam));
      gl.uniform3f(l.kk, 1, 1.5, 2);
      gl.uniform1f(l.px, px);
      gl.uniform1f(l.fios, Math.max(14, Math.round(62 * tam)));
      for (const f of FEIXES) {
        gl.uniform4fv(l.forma, f.forma);
        gl.uniform3fv(l.vv, f.v);
        gl.uniform3fv(l.pp, f.p);
        gl.uniform3fv(l.qq, f.q);
        gl.uniform1f(l.sentido, f.sentido);
        gl.uniform3fv(l.cor, corDoFeixe(t, f.forma[3]));
        gl.drawArrays(gl.TRIANGLES, 0, pontos.length / 2);
      }
    },
    soltar() {
      gl.deleteBuffer(guarda);
      gl.deleteProgram(programa);
    },
  };
}
