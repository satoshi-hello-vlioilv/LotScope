// 開発用の部品（版 3.199.0 に gpui-vm-check.mjs から分けた）: Web の画面と GPUI の画面の字を突き合わせる道具が、字の幅をそろえる決まり。
// 使い手: gpui-vm-check.mjs（ダッシュボード）・gpui-list-check.mjs（一覧）・gpui-acts.mjs（転写・ピッチ計算とマスタ管理）
import fs from "node:fs";
import path from "node:path";

/** 今の画面に見せる字体を決める（手元と CI で同じ字の幅に。英数字がどれも同じ幅の等幅〈Liberation Mono〉と日本語の Noto だけを見せ、
    GPUI の側〈examples/vm_dump.rs の mono〉も同じ幅の表で測る。PC の字体のままだと、幅のきわの物〈日付の札の間引き・狭いと隠す列〉が PC ごとに替わり、
    手元で通った物が CI で落ちた。版 3.189.0）。撮る（--web-shots）ときは、見比べる絵なので PC の字体のまま。
    見せるのはこの 4 つのファイルだけ: フォルダごと見せると、Playwright が配る Chromium は sans-serif を Arial とみなして隣の Liberation Sans を選ぶ
    （組み直した Chromium では等幅のままだったので、手元では通り CI で落ちた）。そろったかは字の幅を測って確かめる（fontsOk） */
const FONTS = ["truetype/liberation/LiberationMono-Regular.ttf", "truetype/liberation/LiberationMono-Bold.ttf", "opentype/noto/NotoSansCJK-Regular.ttc", "opentype/noto/NotoSansCJK-Bold.ttc"]
  .map((f) => `/usr/share/fonts/${f}`);
export function fontConf(dir) {
  const own = path.join(dir, "fonts");
  fs.mkdirSync(own);
  for (const f of FONTS) {
    if (!fs.existsSync(f)) throw new Error(`突き合わせに使う字体がありません（fonts-liberation と fonts-noto-cjk を入れてください）: ${f}`);
    fs.symlinkSync(f, path.join(own, path.basename(f)));
  }
  const alias = (f) => `<alias binding="same"><family>${f}</family><prefer><family>Liberation Mono</family><family>Noto Sans CJK JP</family></prefer></alias>`;
  const file = path.join(dir, "fonts.conf");
  fs.writeFileSync(file, `<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd"><fontconfig><dir>${own}</dir>`
    + `<cachedir>${path.join(dir, "fontcache")}</cachedir>${["sans-serif", "monospace", "serif", "Arial", "Times New Roman"].map(alias).join("")}</fontconfig>`);
  return file;
}
/** 画面の字の幅が、GPUI の側の表（英数字 1229/2048em・日本語 1em）と同じか。違えば幅のきわの差が山ほど出るので、先にそう言って止める */
export async function fontsOk(page, s) {
  // 11.5px は画面で使う小さい字: 大きい字だけを測ると、送り幅を 1px に丸める Chromium（版 3.190.0 の CI）を見逃す
  const SIZES_PX = [100, 11.5];
  const got = await page.evaluate((sizes) => {
    const c = document.createElement("canvas").getContext("2d"), fam = getComputedStyle(document.body).fontFamily;
    return sizes.flatMap((z) => [400, 700].flatMap((w) => [fam, "sans-serif"].map((f) => { c.font = `${w} ${z}px ${f}`; return [z, c.measureText("iW9/21月".repeat(10)).width / 10]; })));
  }, SIZES_PX);
  const want = (z) => z * (6 * 1229 / 2048 + 1), bad = got.filter(([z, x]) => Math.abs(x - want(z)) > z / 100);
  if (bad.length) throw new Error(`${s}: 今の画面の字の幅が決めた字体の幅でない（${bad.map(([z, x]) => `${z}px: ${x.toFixed(2)}。${want(z).toFixed(2)} のはず`).join("・")}）`);
}
