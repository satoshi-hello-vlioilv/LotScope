// 確かめの部品（開発用。版 3.212.0）: 書き出した .xlsx を、今の画面と新しい画面（GPUI）で突き合わせる形にする。
//   unzip(バイト列) → [[中のファイルの名, 字], …]（zip に入れた順。Python の標準の zipfile で読む）
//   exported(頁, ボタン, 撮るか) → 今の画面でボタンを押して受けた { name, bytes }（名前は画面が渡した字。headless は日本語の名前を「download」と返すため）
//   comparable(名前, unzip の答え) → 書き出した時刻と作業フォルダの道をそろえた物（シートは行ごとに分け、違う行がすぐ分かる）
//   setting(名前, 字) → 書き出した設定のファイル（JSON）を比べる形に（書いた時刻をそろえる。名前の日付は、この確かめを流している間の日付ならそろえる〈夜の 12 時をまたいでも比べられ、
//     違う日付は違いとして残る。版 3.218.0〉）
//   watchPictures(頁)・samePicture(頁, GPUI のファイル) → 写した画像の名前と大きさを比べる（版 3.217.0）
// 使い手: xlsx-check.mjs・gpui-list-check.mjs・gpui-vm-check.mjs・gpui-calc-check.mjs
import { execFileSync } from "node:child_process";
import { download } from "./ui-harness.mjs";

const PY = "import io,json,sys,zipfile\nz=zipfile.ZipFile(io.BytesIO(sys.stdin.buffer.read()))\nprint(json.dumps([[n,z.read(n).decode()] for n in z.namelist()]))";
export const unzip = (bytes) => JSON.parse(execFileSync("python3", ["-c", PY], { input: bytes, encoding: "utf8", maxBuffer: 1 << 28 }));

export const exported = async (page, button, shot) => {
  await page.evaluate(() => { const go = TPA.download; TPA.download = (b, name, ...rest) => { window.vmFile = name; TPA.download = go; return go(b, name, ...rest); }; });
  const f = await download(page, () => button.click());
  // 撮るときは、窓（デスクトップ版）が置いた場所を伝えた後の知らせも出す（main.rs の on_download と同じ合図）
  if (shot) await page.evaluate(() => dispatchEvent(new CustomEvent("tpa:saved", { detail: { ok: true, path: `C:\\Users\\user\\Downloads\\${window.vmFile}` } })));
  return { ...f, name: await page.evaluate(() => window.vmFile) };
};

const stamped = (d) => ({ ...d, savedAt: /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z$/.test(d.savedAt) ? "時刻" : d.savedAt });
const day = () => new Date().toLocaleDateString("sv-SE"), DAY0 = day();   // 年-月-日（この PC の日付）
export const setting = (name, d) => ({ name: name.replace(/\d{4}-\d\d-\d\d(?=\.json$)/, (x) => (x >= DAY0 && x <= day() ? "流した日" : x)), json: stamped(typeof d === "string" ? JSON.parse(d) : d) });
const calm = (t) => t.replace(/\d{4}\/\d+\/\d+ \d+:\d\d(:\d\d)?(?=<)/g, "年月日 時分").replace(/>[^<>]*[\\/]([^<>\\/]+)（[^<>]* の版）/g, ">$1（版）");
export const comparable = (name, files) => ({
  name: name.replace(/\d{8}[-_]\d{4}(?= \(\d+\)\.|\.)/, "年月日-時分"),
  files: Object.fromEntries(files.map(([n, t]) => [n, calm(t).replace(/127\.0\.0\.1:\d+/g, "127.0.0.1").split(/(?=<row )/)])),
});

// 今の画面が写した字と画像（「画像 幅×高さ」）を window.vmClip・vmPic に、置いた画像を vmPng に控える（置かない。GPUI の側は scene.rs の saved・logical）
export const watchPictures = (page) => page.evaluate(() => {
  const shape = async (blob) => {
    const b = await createImageBitmap(blob), a = new Uint8Array(await blob.arrayBuffer());
    window.vmPic = btoa(Array.from(a, (c) => String.fromCharCode(c)).join(""));
    return [b.width, b.height].map((v) => Math.round(v / devicePixelRatio));   // 窓の拡大率が違っても比べられる形（論理の px）
  };
  navigator.clipboard.writeText = async (t) => { window.vmClip = t; };
  navigator.clipboard.write = async ([it]) => { window.vmClip = `画像 ${(await shape(await it.getType("image/png"))).join("×")}`; };
  const go = TPA.download;
  TPA.download = async (b, name, ...rest) => { if (!/\.png$/.test(name)) return go(b, name, ...rest); window.vmPng = { name, image: await shape(b) }; };
});
export const pictureOf = (page) => page.evaluate(() => ({ clip: window.vmClip || "", pic: window.vmPic }));
// 切り出しの端の丸め方が違うので 2px まで同じとみなす
export const near = (p, q) => p.length === 2 && p.every((v, i) => Math.abs(v - q[i]) <= 2);
// 置いた画像を比べる（どちらにも無ければ null。名前の時刻は抜く。今の画面が写し終わるのは、押した少し後）
export async function samePicture(page, files) {
  const pics = files.filter((f) => f.image), bare = (f) => f.name.replace(/\d{8}_\d{6}/, "");
  if (pics.length) await page.waitForFunction(() => window.vmPng, null, { timeout: 10000 }).catch(() => {});
  const web = await page.evaluate(() => window.vmPng);
  if (!web && !pics.length) return null;
  const ok = !!web && pics.length === 1 && bare(web) === bare(pics[0]) && near(web.image, pics[0].image);
  return { ok, name: `${pics[0]?.name} ${pics[0]?.image.join("×")}`, diff: ok ? [] : [{ at: "", web: JSON.stringify(web), gpui: JSON.stringify(pics) }] };
}
