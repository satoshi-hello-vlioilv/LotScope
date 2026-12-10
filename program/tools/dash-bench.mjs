// 測り（開発用。版 3.152.0）: ダッシュボードの最初の描き出しと、パネルごとの数えの所要を、作業実績を大きくした場面で測る。
// 列の写し（desktop/src/colcache.rs）が、同じ設備ファイルを別々に読み直す形をどれだけ短くするかを、写しなし（TPA_COLCACHE_OFF=1）と並べて見る。
//   node program/tools/dash-bench.mjs [設備 1 台の作業実績の行=60000] [散らす日数=1095] [回数=3]
// 3 年（1095 日）・1 台 6 万行・12 台の場面（1 日 約 55 行）。1 回ごとに窓の開発用サーバーを起こし直す（冷たい最初の 1 回を測る）。
// 窓は最適化して組んだ物で測る: `cd desktop && cargo build --release --example ui_serve` のあと `TPA_UI_EXE=desktop/target/release/examples/ui_serve`
// （debug の窓は述語の評価・集計が遅く、実際の窓と比が違う）。時間は機械で替わるので、この本は数を出すだけで時間の合否は付けない（終了コード 0）。
// 答えが同じことは tests/colcache.rs と、TPA_COLCACHE_MIN=0 で流す焼いた表の突き合わせの試験（pivot_parity・dash_parity・ops_parity・dashboards_parity）が見る
import { launch } from "./ui-harness.mjs";

const rows = process.argv[2] || "60000";
const days = process.argv[3] || "1095";
const runs = Math.max(1, Number(process.argv[4] || 3));

const median = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];

async function once(off) {
  process.env.TPA_UI_WORK_ROWS = rows;
  process.env.TPA_UI_WORK_DAYS = days;
  if (off) process.env.TPA_COLCACHE_OFF = "1";
  else delete process.env.TPA_COLCACHE_OFF;
  const app = await launch();
  try {
    const t0 = Date.now();
    const page = await app.newPage("light", { width: 1728, height: 1152 }, { screen: "dash" });
    const draw = Date.now() - t0;
    const q = await page.evaluate(() =>
      performance.getEntriesByType("resource").filter((e) => e.name.includes("/api/dashboard/query")).map((e) => Math.round(e.duration)));
    await page.context().close();
    return { draw, slowest: Math.max(...q), sum: q.reduce((a, b) => a + b, 0), n: q.length };
  } finally {
    await app.close();
  }
}

const result = {};
for (const [name, off] of [["写しなし", true], ["写しあり", false]]) {
  const all = [];
  for (let i = 0; i < runs; i++) all.push(await once(off));
  result[name] = { draw: median(all.map((x) => x.draw)), slowest: median(all.map((x) => x.slowest)), sum: median(all.map((x) => x.sum)), n: all[0].n };
}
console.log(`設備 1 台 ${rows} 行・${days} 日に散らす・冷たい最初の描き出し ${runs} 回の中央値`);
for (const [name, r] of Object.entries(result)) {
  console.log(`  ${name}: 描き終わり ${r.draw} ms・いちばん遅いパネル ${r.slowest} ms・パネル ${r.n} 本の所要の合計 ${r.sum} ms`);
}
const [a, b] = [result["写しなし"], result["写しあり"]];
console.log(`  差: 描き終わり ${b.draw - a.draw} ms・いちばん遅いパネル ${b.slowest - a.slowest} ms・合計 ${b.sum - a.sum} ms`);
process.exit(0);
