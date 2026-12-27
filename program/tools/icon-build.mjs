/* アプリのアイコンと、起動画面のコイルの絵を描いて焼く（版 3.201.0）。

   絵の話: 現場のアルミのコイル（＝ロット）がほどけて板になり、その上に数字（グラフの棒）が立つ。最後の琥珀の棒が「いま」。
   出す物（どれも追跡ファイル。組むたびには描かない）:
     desktop/icons/icon.svg    元の絵（大きい形。直すのはこの台本）
     desktop/icons/icon.ico    16・20・24・32・40・48・64・256px。16・20 は棒 2 本、24〜48 は平らな棒 3 本の形（細い筋は小さいと濁る）
     desktop/icons/icon.png    256px（窓の絵）
     desktop/splash/coil.svg   起動画面のコイル（棒と板は splash/index.html が進み具合で描く）
   使い方: node program/tools/icon-build.mjs            … 焼き直す
           node program/tools/icon-build.mjs --sheet 出力.png … 焼かずに、全部の大きさを明るい地と暗い地に並べて撮る
   焼いた物が Windows の読める形かは desktop/tests/icon_files.rs が見る。終了コード 0 で OK */
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const DESKTOP = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../desktop");
const SIZES = [16, 20, 24, 32, 40, 48, 64, 256];
const f = (n) => +n.toFixed(2);

/* ---- 部品 ---- */
const stops = (list) => list.map(([o, c, a = 1]) => `<stop offset="${o}" stop-color="${c}"${a < 1 ? ` stop-opacity="${a}"` : ""}/>`).join("");
const linear = (id, [x1, y1, x2, y2], ...list) =>
  `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${f(x1)}" y1="${f(y1)}" x2="${f(x2)}" y2="${f(y2)}">${stops(list)}</linearGradient>`;
const radial = (id, [cx, cy, r], ...list) => `<radialGradient id="${id}" gradientUnits="userSpaceOnUse" cx="${cx}" cy="${cy}" r="${r}">${stops(list)}</radialGradient>`;

/** 角の丸い四角（超楕円。角と辺の境が見えない） */
function tile(margin) {
  const R = 128 - margin, bend = (v) => Math.sign(v) * Math.abs(v) ** 0.4;
  const at = (i) => `${f(128 + R * bend(Math.cos(i / 80 * Math.PI)))} ${f(128 + R * bend(Math.sin(i / 80 * Math.PI)))}`;
  return `M${Array.from({ length: 160 }, (_, i) => at(i)).join("L")}Z`;
}

/** 金属の端面の明るさ（0〜1）。旋盤で挽いた面は、光が向かい合う 2 つの筋に見える */
function shine(a) {
  const ray = (at, width) => Math.exp(-((Math.atan2(Math.sin(a - at), Math.cos(a - at)) / width) ** 2));
  return Math.min(1, 0.16 + 0.95 * ray(-2.25, 0.42) + 0.8 * ray(0.85, 0.36) + 0.32 * ray(-0.75, 0.3) + 0.28 * ray(2.5, 0.3));
}
const SHADE = [[0x6f, 0x8b, 0x9b], [0xfb, 0xfe, 0xff]];
const metal = (t) => "#" + SHADE[0].map((v, i) => Math.round(v + (SHADE[1][i] - v) * t).toString(16).padStart(2, "0")).join("");

/** アルミのコイル（斜めに見た筒。c: cx・cy・R と奥行き dx・dy）。wraps は端面の巻きの線の数、line はその太さ */
function coil({ cx, cy, R, dx, dy }, { facets = 96, wraps = 11, line = 1 } = {}) {
  const len = Math.hypot(dx, dy), ux = -dy / len * R, uy = dx / len * R;
  const core = R * 0.34, inner = f(core * 0.88), on = (a) => `${f(cx + R * Math.cos(a))} ${f(cy + R * Math.sin(a))}`;
  const ring = (r, attrs) => `<circle cx="${cx}" cy="${cy}" r="${f(r)}" ${attrs}/>`;
  let seed = 7;
  const rnd = () => (seed = seed * 16807 % 2147483647) / 2147483647;   // 巻きの間の揺らぎ（いつ焼いても同じ）
  const defs = linear("side", [cx - ux, cy - uy, cx + ux, cy + uy], [0, "#8fa8b4"], [0.1, "#dbe7ec"], [0.17, "#ffffff"], [0.23, "#b4c8d1"],
    [0.45, "#6c8a99"], [0.72, "#35536a"], [0.88, "#58798a"], [1, "#263f51"]) + `<clipPath id="hole">${ring(inner, "")}</clipPath>`;
  let art = `<path d="M${f(cx - ux)} ${f(cy - uy)}l${dx} ${dy}A${R} ${R} 0 0 1 ${f(cx + ux + dx)} ${f(cy + uy + dy)}l${-dx} ${-dy}Z" fill="url(#side)"/>` + ring(R, 'fill="#8ea7b4"');
  for (let i = 0; i < facets; i++) {
    const a = i / facets * 2 * Math.PI, b = (i + 1.25) / facets * 2 * Math.PI;
    art += `<path d="M${cx} ${cy}L${on(a)}A${R} ${R} 0 0 1 ${on(b)}Z" fill="${metal(shine((a + b) / 2))}"/>`;
  }
  for (let i = 0; i < wraps; i++) {
    const r = core + R * 0.05 + (R - core - R * 0.07) * (i + 0.2 + rnd() * 0.6) / wraps;
    art += ring(r, `fill="none" stroke="#1d4256" stroke-opacity="${f(0.16 + rnd() * 0.3)}" stroke-width="${f((0.5 + rnd() * 0.8) * line)}"`);
  }
  art += ring(R - 0.6 * line, `fill="none" stroke="#fff" stroke-opacity=".8" stroke-width="${f(1.2 * line)}"`)
    + ring(core, 'fill="#c3d3da"') + ring(inner, 'fill="#35586b"')
    + `<circle cx="${f(cx + dx * 0.3)}" cy="${f(cy + dy * 0.3)}" r="${inner}" fill="#0b2134" clip-path="url(#hole)"/>`;   // 芯の厚みは、奥の穴のずれで見せる
  return { defs, art };
}

/** 棒の 3 面の色（t=青緑・a=琥珀。f 前・t 上・s 横） */
const barDefs = (top, bottom) => linear("tf", [0, top, 0, bottom], [0, "#a5f2e4"], [1, "#45b5a8"]) + linear("tt", [0, top, 0, bottom], [0, "#dffaf4"], [1, "#b5f2e7"])
  + linear("ts", [0, top, 0, bottom], [0, "#4faea3"], [1, "#1f6f70"]) + linear("af", [0, top, 0, bottom], [0, "#ffd984"], [1, "#ff9f2c"])
  + linear("at", [0, top - 10, 0, top + 20], [0, "#fff7df"], [1, "#ffe6ad"]) + linear("as", [0, top, 0, bottom], [0, "#e5952a"], [1, "#b35e10"]);
const bar = (x, y, w, h, dx, dy, c) => `<path d="M${x} ${y}V${y - h}h${w}V${y}Z" fill="url(#${c}f)"/>`
  + `<path d="M${x} ${y - h}l${dx} ${dy}h${w}l${-dx} ${-dy}Z" fill="url(#${c}t)"/><path d="M${x + w} ${y - h}l${dx} ${dy}V${y + dy}L${x + w} ${y}Z" fill="url(#${c}s)"/>`;

/* ---- 絵 ---- */
const GROUND = linear("bg", [30, 0, 220, 256], [0, "#1f6382"], [0.45, "#143a57"], [1, "#0a1a2d"]);
const svg = (margin, defs, art) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><defs><clipPath id="tile"><path d="${tile(margin)}"/></clipPath>${GROUND}${defs}</defs>`
  + `<path d="${tile(margin)}" fill="url(#bg)"/><g clip-path="url(#tile)">${art}</g></svg>\n`;

/** 大きい形（64px から）: 斜めに見たコイル・ほどけた板・3 本の棒 */
function large() {
  const C = { cx: 66, cy: 138, R: 48, dx: 27, dy: -16 }, base = C.cy + C.R, end = 226, k = 0.6, { cx, dx, dy } = C;
  const { defs, art } = coil(C), bx = f(dx * k), by = f(dy * k);
  const bars = [[146, 40, "t"], [175, 74, "t"], [204, 116, "a"]].map(([x, h, c]) =>
    `<path d="M${x - 1} ${base - 4}l${bx} ${by}h25l${-bx} ${-by}Z" fill="#063b40" opacity=".34"/>` + bar(x, base - 5, 17, h, bx, by, c)).join("");
  return svg(8, defs + barDefs(base - 121, base - 5)
    + linear("strip", [cx, 0, end + dx, 0], [0, "#e8f1f4"], [0.3, "#9fd5d2"], [1, "#4fc4b6"])
    + radial("glow", [218, 96, 62], [0, "#ffb84a", 0.42], [1, "#ffb84a", 0])
    + linear("rim", [40, 0, 200, 256], [0, "#fff", 0.55], [0.35, "#fff", 0.06], [1, "#fff", 0]),
  `<g transform="translate(12 20) scale(.9)"><circle cx="218" cy="96" r="62" fill="url(#glow)"/><ellipse cx="${cx + 62}" cy="${base + 8}" rx="112" ry="8" fill="#020a12" opacity=".4"/>`
    + `<path d="M${cx} ${base}H${end}l${dx} ${dy}H${cx + dx}Z" fill="url(#strip)"/><path d="M${cx - 6} ${base - 1}H${end}v6H${cx + 46}Q${cx + 18} ${base + 5} ${cx - 6} ${base - 1}Z" fill="#f4fbfc"/>`
    + `<path d="M${end} ${base - 1}l${dx} ${dy}v6l${-dx} ${-dy}Z" fill="#2c8d86"/>${art}${bars}</g><path d="${tile(9.2)}" fill="none" stroke="url(#rim)" stroke-width="2.4"/>`);
}

/** 小さい形（48px まで）: 平らなコイルと棒。tiny（20px まで）は棒 2 本 */
function small(tiny) {
  const cx = 78, cy = 132, R = tiny ? 60 : 56, base = cy + R, w = tiny ? 34 : 24;
  const bars = tiny ? [[148, 66, "t"], [190, 134, "a"]] : [[144, 50, "t"], [174, 88, "t"], [204, 134, "a"]];
  const disc = (r, attrs) => `<circle cx="${cx}" cy="${cy}" r="${f(r)}" ${attrs}/>`;
  return svg(4, barDefs(base - 148, base - 18) + linear("strip", [60, 0, 240, 0], [0, "#d5e4e9"], [0.5, "#6fd0c4"], [1, "#8ff0df"])
    + linear("face", [cx - R * 0.7, cy - R * 0.7, cx + R * 0.7, cy + R * 0.7], [0, "#ffffff"], [0.42, "#b9ccd5"], [0.6, "#93acb8"], [1, "#eef6f8"]),
  `<rect x="${cx}" y="${base - 18}" width="${232 - cx}" height="18" rx="4" fill="url(#strip)"/>`
    + bars.map(([x, h, c]) => `<rect x="${x}" y="${base - 18 - h}" width="${w}" height="${h}" fill="url(#${c}f)"/>`).join("")
    + disc(R, 'fill="url(#face)"') + (tiny ? "" : disc(R * 0.68, 'fill="none" stroke="#33586b" stroke-opacity=".8" stroke-width="7"')) + disc(R * (tiny ? 0.3 : 0.34), 'fill="#0f2c44"')
    + `<path d="${tile(tiny ? 8 : 6)}" fill="none" stroke="#9fd0de" stroke-opacity=".45" stroke-width="${tiny ? 9 : 5}"/>`);   // 暗いタスクバーでも形が溶けない縁
}
const icon = (px) => (px >= 64 ? large() : small(px <= 20));

/** 起動画面のコイル（座標は splash/index.html の場面〈1600×1000〉と同じ。棒と板はそちらで描く） */
function splashCoil() {
  const { defs, art } = coil({ cx: 330, cy: 600, R: 180, dx: 104, dy: -62 }, { facets: 144, wraps: 26, line: 2.1 });
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="140 340 490 450"><defs>${defs}</defs>${art}</svg>\n`;
}

/* ---- 焼く ---- */
/** 大きさごとの PNG を 1 つの .ico に（16 バイトの項を並べ、後ろに PNG） */
function ico(pngs) {
  const head = Buffer.alloc(6 + 16 * pngs.length);
  head.writeUInt16LE(1, 2); head.writeUInt16LE(pngs.length, 4);
  let at = head.length;
  pngs.forEach(([px, png], i) => {
    const e = 6 + 16 * i;
    head[e] = head[e + 1] = px % 256; head.writeUInt16LE(1, e + 4); head.writeUInt16LE(32, e + 6);
    head.writeUInt32LE(png.length, e + 8); head.writeUInt32LE(at, e + 12);
    at += png.length;
  });
  return Buffer.concat([head, ...pngs.map(([, png]) => png)]);
}

const { chromium } = createRequire(import.meta.url)("playwright");
const browser = await chromium.launch();
const sheet = process.argv.indexOf("--sheet");
const uri = (s) => `data:image/svg+xml;base64,${Buffer.from(s).toString("base64")}`;
if (sheet > 0) {
  const page = await browser.newPage({ viewport: { width: 760, height: 400 }, deviceScaleFactor: 2 });
  const row = (bg) => `<div style="background:${bg};padding:16px;display:flex;gap:18px;align-items:center">${SIZES.map((px) => `<img width="${px / (px > 64 ? 1.6 : 2)}" src="${uri(icon(px))}">`).join("")}</div>`;
  await page.setContent(`<body style="margin:0">${row("#f3f3f3")}${row("#1f1f1f")}`);
  await page.screenshot({ path: process.argv[sheet + 1] });
} else {
  const page = await browser.newPage({ viewport: { width: 256, height: 256 } });
  const pngs = [];
  for (const px of SIZES) {
    await page.setContent(`<body style="margin:0"><img style="display:block" width="${px}" height="${px}" src="${uri(icon(px))}">`);
    pngs.push([px, await page.screenshot({ omitBackground: true, clip: { x: 0, y: 0, width: px, height: px } })]);
  }
  const write = (rel, data) => { fs.writeFileSync(path.join(DESKTOP, rel), data); console.log(`書きました: desktop/${rel}（${data.length} バイト）`); };
  write("icons/icon.svg", large());
  write("icons/icon.ico", ico(pngs));
  write("icons/icon.png", pngs.at(-1)[1]);
  write("splash/coil.svg", splashCoil());
}
await browser.close();
