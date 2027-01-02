// 開発用の部品（版 3.229.0 に gpui-calc-check.mjs から分けた）: 筋書きの表を両方の画面で流し、押した後の字を大きさごとに比べて、焼いた答えとも比べる流れ。
// 使い手: gpui-calc-check.mjs（転写・ピッチ計算）・gpui-master-check.mjs（マスタ管理）・gpui-head-check.mjs（見出しの帯）
//
// 使い手が渡す物: 押す所の名前 → 今の画面の CSS（sel）・自分だけの手順（press。返り値が false なら共通の手順へ）・今の画面の字（webOf）と
// GPUI の見せる値（gpuiOf → Web と比べる物・焼く物）・数の許す幅（loose）。筋書きに web（Web だけの手順）を書くときは理由 why が要る
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { launch, answered, parseView, sleep, ownedWork, removeWork, waitDash, PROGRAM } from "./ui-harness.mjs";
import { fontConf, fontsOk } from "./gpui-fonts.mjs";

const argv = process.argv.slice(2), arg = (k) => { const i = argv.indexOf(k); return i >= 0 ? argv[i + 1] : null; };
export const SHOTS = arg("--web-shots") && path.resolve(arg("--web-shots"));
export const FIX = path.join(PROGRAM, "tests", "fixtures");
const KEYS = { tab: "Tab", shift: "Shift", ctrl: "Control", alt: "Alt", enter: "Enter", escape: "Escape", up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", delete: "Delete", f2: "F2", f10: "F10" };
/** 手順のキー（shift+ctrl+right など）→ Playwright の名 */
const keyOf = (k) => k.split("+").map((x) => KEYS[x] || x).join("+");

/** つかんで置く（dnd:元>先|所。所は left・right か、無ければ真ん中。scene.rs の dnd と同じ 5 回の動き）。hold は放さない */
export async function dragTo(page, rest, sel, hold) {
  const [, from, to, at] = rest.match(/^(.*?)>(.*?)(?:\|(left|right))?$/), [a, b] = [await page.locator(sel(from)).boundingBox(), await page.locator(sel(to)).boundingBox()];
  const x = a.x + a.width / 2, y = a.y + a.height / 2, dx = ({ left: b.x + 4, right: b.x + b.width * 0.75 }[at] ?? b.x + b.width / 2) - x, dy = b.y + b.height / 2 - y;
  await page.mouse.move(x, y);
  await page.mouse.down();
  for (let i = 1; i <= 5; i++) await page.mouse.move(x + (dx * i) / 5, y + (dy * i) / 5);
  if (!hold) await page.mouse.up();
}

/** 違う所（道と両方の値）。loose(道, Web の値) … 同じとみなす数の幅・special[道](web, gpui, 親の web, 親の gpui) … その道だけの比べ方 */
export function differ({ loose = () => 0, special = {} } = {}) {
  return function diff(web, gpui, at = "") {
    if (web && gpui && typeof web === "object" && typeof gpui === "object")
      return [...new Set([...Object.keys(web), ...Object.keys(gpui)])].flatMap((k) => {
        const to = `${at}.${k}`;
        return special[to] ? special[to](web[k], gpui[k], web, gpui) : diff(web[k], gpui[k], to);
      });
    const room = loose(at, web);
    return web === gpui || (room && Math.abs(web - gpui) <= room) ? [] : [{ at, web, gpui }];
  };
}

/** 場面の作り物の答え（answer:道|状態|本文）。GPUI の場面（examples/common/scene.rs）と同じ形。wait は決め直すまで待たせ、read(本文) が本文を作り替える */
async function answer(page, mine, rest, read) {
  const [, to, status, text] = rest.match(/^([^|]*)\|(\d+)\|(.*)$/s), fresh = !mine.answers.has(to);
  mine.answers.set(to, { status: +status, text });
  if (fresh) await page.route((u) => u.pathname === to, async (r) => {
    while (mine.answers.get(to).text === "wait") { if (page.isClosed()) return; await sleep(50); }
    const a = mine.answers.get(to), body = (await read?.(a.text, page)) ?? a.text;
    await r.fulfill({ status: a.status, contentType: "application/json", body }).catch(() => { /* 中止した問い合わせ */ });
  });
}

/** 筋書きを流して比べる。name … 表と焼いた答えの名（gpui_<name>_acts.json・gpui_vm_<name>.json）・what … 画面の名 */
export async function runActs({ name, what, sel, press, calm, webOf, gpuiOf, diff = differ(), read }) {
  const BLESS = argv.includes("--bless"), ONLY = arg("--only"), BAKED = path.join(FIX, `gpui_vm_${name}.json`), DESKTOP = path.resolve(PROGRAM, "..", "desktop");
  const EXE = process.env.TPA_VM_DUMP || path.join(DESKTOP, "target", "debug", "examples", os.platform() === "win32" ? "vm_dump.exe" : "vm_dump");
  const DOC = JSON.parse(fs.readFileSync(path.join(FIX, `gpui_${name}_acts.json`), "utf8")), words = (ONLY || "").split("|"), ACTS = DOC.acts.filter((a) => words.some((w) => a.name.includes(w)));
  const stop = (why) => { console.log(`NG  ${why}`); process.exit(1); };
  if (BLESS && ONLY) stop("--only と --bless は一緒に使えません（焼いた答えは全部の筋書きで書く）");
  const ALL = DOC.sizes, own = argv.filter((a) => /^\d+x\d+$/.test(a)), sizes = own.length ? own : ALL;
  if (own.some((s) => !ALL.includes(s)) || !ACTS.length) stop(`筋書きか大きさがありません（大きさ: ${ALL.join("・")}）`);

  let n = 0, bad = 0;
  const check = (title, ds) => { n++; if (ds.length) { bad++; console.log(`NG  ${title}\n    ${JSON.stringify(ds.slice(0, 24)).slice(0, 3200)}`); } else console.log(`OK  ${title}`); };
  check("web の手順には理由（why）がある", ACTS.filter((a) => a.web && !a.why).map((a) => a.name));

  const PAGES = new Map(), mineOf = (page) => PAGES.get(page) || PAGES.set(page, { answers: new Map() }).get(page);
  const wait = async (page) => {
    await sleep(350);
    // 待たせている答え（answer:…|wait）があるときは、返るのを待たない
    if (![...mineOf(page).answers.values()].some((a) => a.text === "wait")) await answered(page);
    await calm?.(page);
  };
  const step = async (page, st) => {
    const [, kind, rest] = st.match(/^(?:([a-z]+):)?(.*)$/s), mine = mineOf(page);
    if (kind === "answer") return answer(page, mine, rest, read);
    if (kind === "rest") return sleep(+rest);
    // 画面を起こし直す（起こすときに読む答えを、前の手順で決めておく）
    if (st === "reload") { await page.reload(); await waitDash(page); return wait(page); }
    const done = await press?.(page, kind, rest, mine);
    if (done === "still") return;
    if (!done) {
      if (kind === "key") await page.keyboard.press(keyOf(rest));
      else if (kind === "type") { const i = rest.lastIndexOf("="); await page.fill(sel(rest.slice(0, i)), rest.slice(i + 1)); }
      else if (kind === "pick") { const i = rest.indexOf("|"); await page.selectOption(sel(rest.slice(0, i)), rest.slice(i + 1)); }
      else if (kind === "dbl") await page.dblclick(sel(rest));
      else await page.click(sel(st));
    }
    await wait(page);
  };

  const WORK = ownedWork(`tpa-${name}check-`);
  try {
    const out = path.join(WORK, "vm.json"), acts = path.join(WORK, "acts.json");
    fs.writeFileSync(acts, JSON.stringify({ ...DOC, sizes, acts: ACTS }));
    if (!SHOTS) process.env.FONTCONFIG_FILE = fontConf(WORK);
    const env = { ...process.env };
    delete env.FONTCONFIG_FILE;
    await promisify(execFile)(EXE, [out, "--sizes", "none", "--acts", acts], { env, maxBuffer: 1 << 26, cwd: path.join(DESKTOP, "ui") });
    const dump = JSON.parse(fs.readFileSync(out, "utf8")), baked = fs.existsSync(BAKED) ? JSON.parse(fs.readFileSync(BAKED, "utf8")).acts : {}, keep = {};
    await Promise.all(sizes.map(async (s) => {
      const h = await launch(), errs = [];
      try {
        for (const [i, a] of ACTS.entries()) {
          const got = gpuiOf(dump.acts[s]?.[a.name] || {});
          if (!got) { check(`${s}: 「${a.name}」の${what}を GPUI が書いている`, [{ at: "", gpui: null }]); continue; }
          const page = await h.newPage("light", parseView(s), { screen: "dash" });
          page.on("pageerror", (e) => errs.push(`${a.name}: ${e.message}`));
          if (!i && !SHOTS) await fontsOk(page, s);
          for (const st of a.web || a.steps) await step(page, st);
          if (SHOTS) { fs.mkdirSync(SHOTS, { recursive: true }); await page.screenshot({ path: path.join(SHOTS, `web-${name}${DOC.acts.indexOf(a) + 1}-${s}.png`) }); }
          const [web, mine] = got.fit(await webOf(page, mineOf(page)));
          check(`${s}: 「${a.name}」（${a.steps.join(" → ")}）の後の字が Web の画面と同じ${got.size || ""}`, diff(web, mine));
          (keep[s] ||= {})[a.name] = got.keep;
          if (!BLESS) check(`${s}: 「${a.name}」が焼いた答えと同じ`, a.name in (baked[s] || {}) ? diff(baked[s][a.name], got.keep) : [{ at: "", web: "焼いた答えがありません（--bless）" }]);
          await page.context().close();
        }
      } finally {
        check(`${s}: Web の画面の誤りが無い`, errs);
        await h.close();
      }
      check(`${s}: 押せる物が潰れず、横に切れない`, Object.entries(dump.layout?.[s] || {}).flatMap(([a, l]) => [...l.narrow, ...l.cut].map((x) => `${a}: ${x}`)));
    }));
    if (BLESS && !bad) {
      const size = (s) => ` "${s}": {\n${ACTS.filter((a) => a.name in keep[s]).map((a) => `  ${JSON.stringify(a.name)}: ${JSON.stringify(keep[s][a.name])}`).join(",\n")}\n }`;
      ALL.filter((s) => !keep[s]).forEach((s) => { keep[s] = baked[s] || {}; });
      fs.writeFileSync(BAKED, `{\n"//": "gpui-${name}-check.mjs --bless が書く（GPUI の${what}の見せる値。Web の画面と合った物）。手で直さない",\n"acts": {\n${ALL.map(size).join(",\n")}\n}}\n`);
      console.log(`焼きました: program/tests/fixtures/gpui_vm_${name}.json`);
    } else if (BLESS) console.log("NG  Web と合わないので焼きません");
  } finally { removeWork(WORK); }
  console.log(`${n - bad} / ${n} OK`);
  process.exit(bad ? 1 : 0);
}
