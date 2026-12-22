// Renders the README banner (docs/readme/<lang>/header.webp) around a real screenshot.
// usage: node header.mjs <en|pt>   needs playwright and ImageMagick
import { execFileSync } from 'node:child_process';
import { readFileSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const { chromium } = createRequire(import.meta.url)('playwright');
const root = fileURLToPath(new URL('../../', import.meta.url));
const lang = process.argv[2] === 'pt' ? 'pt' : 'en';
const data = (path, mime) => `data:${mime};base64,${readFileSync(root + path).toString('base64')}`;
const font = (family, file, weight) =>
  `@font-face{font-family:${family};font-weight:${weight};src:url(${data(`assets/fonts/${file}`, 'font/ttf')})}`;

// Numbers come from the performance table of the README.
const text = {
  en: ['The file explorer that never waits for the disk.', 'Native Rust · Windows, Linux and macOS · updates itself', '100k files · ~100 ms', 'fuzzy filter · ~1 ms', '4× faster than ls -l'],
  pt: ['O explorer de arquivos que nunca espera pelo disco.', 'Rust nativo · Windows, Linux e macOS · se atualiza sozinho', '100 mil arquivos · ~100 ms', 'filtro fuzzy · ~1 ms', '4× mais rápido que o ls -l'],
}[lang];

const html = `<!doctype html><style>
${font('Sora', 'Sora-SemiBold.ttf', 600)}${font('Manrope', 'Manrope-Medium.ttf', 500)}${font('Mono', 'JetBrainsMono-Regular.ttf', 400)}
*{margin:0;box-sizing:border-box}
body{width:1280px;height:440px;background:transparent}
main{position:relative;width:1280px;height:440px;border-radius:24px;overflow:hidden;background:linear-gradient(120deg,#101418,#1b2027 55%,#13263a);font-family:Manrope;color:#f3f6fa}
main::before{content:"";position:absolute;inset:0;background:radial-gradient(560px 380px at 78% 60%,#4cc2ff38,transparent 70%),radial-gradient(420px 300px at 8% 0,#4cc2ff1f,transparent 70%)}
section{position:absolute;left:64px;top:74px;width:560px}
.brand{display:flex;align-items:center;gap:22px}
.brand img{width:92px;height:92px}
h1{font:600 84px/1 Sora;letter-spacing:-3px}
h2{white-space:nowrap;font:500 ${lang === 'pt' ? 23 : 25}px/1.35 Manrope;margin-top:30px}
p{font:500 16.5px/1.4 Manrope;color:#a9b4c2;margin-top:8px}
ul{display:flex;flex-wrap:wrap;gap:10px;list-style:none;padding:0;margin-top:26px}
li{font:400 13.5px/1 Mono;color:#8fd8ff;padding:10px 12px;border:1px solid #4cc2ff55;border-radius:8px;background:#4cc2ff14}
.shot{position:absolute;left:668px;top:58px;width:760px;border-radius:12px;border:1px solid #ffffff24;box-shadow:0 30px 70px #000a,0 0 0 1px #0008}
</style><main><section><div class="brand"><img src="${data('assets/logo.svg', 'image/svg+xml')}"><h1>arbor</h1></div>
<h2>${text[0]}</h2><p>${text[1]}</p><ul>${text.slice(2).map((s) => `<li>${s}</li>`).join('')}</ul></section>
<img class="shot" src="${data(`docs/readme/${lang}/thumbnails.webp`, 'image/webp')}"></main>`;

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 440 }, deviceScaleFactor: 2 });
await page.setContent(html);
await page.evaluate(() => Promise.all([document.fonts.ready, ...[...document.images].map((i) => i.decode())]));
const png = `${root}docs/readme/${lang}/header.png`;
await page.screenshot({ path: png, omitBackground: true });
await browser.close();
execFileSync('convert', [png, '-quality', '90', '-define', 'webp:method=6', png.replace('.png', '.webp')]);
rmSync(png);
