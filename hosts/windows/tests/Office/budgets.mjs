// The time budgets of e2e.mjs: the add-in's commands timed on a thesis and on a 200-formula document (fixtures.mjs),
// from the click (the editor's Insert, a Ribbon button, a confirmation's OK) to the moment the host has finished,
// seen from outside (document.ps1 watch). Every command is measured first; the run then fails if one went over.
import { spawn } from "node:child_process";
import { copyFileSync } from "node:fs";
import path from "node:path";
import {
  HOST, WPS, kit, work, doc, sleep, log, wordOn, insertFormat, waitFor, page, check, openEditor, press, menu,
  popupList, INSERT, list, b64,
} from "./harness.mjs";
import { writeParts } from "./fixtures.mjs";
import { setLatex } from "./level2.mjs";

// milliseconds per command and host: about twice the time measured on the development PC (Word 16.0.14334, 2026-11-30;
// the number format, the update and a numbered insert in the 200-formula document 2026-12-21; see README.md), so a slower
// day passes and a command that became much slower does not
const BUDGETS = {
  word: {
    "thesis: LaTeX to MathType (631)": 150000, "thesis: number all (31)": 25000, "thesis: inline Word equation": 1000,
    "thesis: numbered MathType in chapter 3": 3000, "thesis: numbered Word equation in chapter 3": 3000,
    "thesis: display MathType at the end": 1000, "thesis: edit a MathType object": 1000, "thesis: update numbers": 3000,
    "thesis: reference dialog": 3000, "thesis: insert reference": 1000, "thesis: number format": 15000,
    "thesis: all to Word equations (631)": 180000,
    "200: LaTeX to Word equations": 12000, "200: number all (60)": 32000, "200: number format": 5000,
    "200: update numbers": 1500, "200: numbered at the start": 1500, "200: edit an equation in the middle": 1000,
    "200: all to MathType": 45000, "200: all to Word equations": 80000, "200: all to LaTeX": 25000,
  },
};
// WPS 12.1.0.29690 (32-bit), 2026-11-30
BUDGETS.wps = {
  ...BUDGETS.word,
  "thesis: LaTeX to MathType (631)": 30000, "thesis: number all (31)": 8000, "thesis: inline Word equation": 1600,
  "thesis: numbered MathType in chapter 3": 4500, "thesis: numbered Word equation in chapter 3": 4500,
  "thesis: display MathType at the end": 2000, "thesis: edit a MathType object": 1700, "thesis: update numbers": 4500,
  "thesis: reference dialog": 3000, "thesis: insert reference": 2000, "thesis: number format": 12000,
  "thesis: all to Word equations (631)": 30000,
  "200: LaTeX to Word equations": 6000, "200: number all (60)": 5000, "200: number format": 14000,
  "200: update numbers": 1000, "200: numbered at the start": 1000, "200: edit an equation in the middle": 1000,
  "200: all to MathType": 16000, "200: all to Word equations": 14000, "200: all to LaTeX": 8000,
};

const results = [];
// ONLY=<regex>: only the matching commands are timed; THESIS=<docx>: a thesis this mode converted and numbered before
// (thesis-numbered.docx in an earlier work folder) is used instead of a new one
const only = process.env.ONLY ? new RegExp(process.env.ONLY) : null;
const prepared = process.env.THESIS ?? null;
// the document open in the host
let current = doc;

// Starts watching document `file` for `what`, runs `trigger` (which returns the click's time), and records the time
// until the watch saw the host finish.
// (`always`: a step the others need, timed whatever ONLY says)
async function timed(name, file, what, trigger, extra = {}, always = false) {
  if (only && !always && !only.test(name)) return null;
  const budget = BUDGETS[HOST][name];
  // what must happen before the click (opening the editor), done before the watch starts: the watch takes any change
  // after it is ready for the command's
  await trigger.prepare?.();
  // a dialog of the add-in: until its window is listed (a poll is one popups.ps1 run, about 0.3 s, so the time is that much
  // too long at most); the document watch cannot see it, as the host is held by the dialog
  if (what === "dialog") {
    const t0 = await trigger();
    await waitFor(`${name}: the dialog`, async () => (await popupList()).some((p) => p.title === extra.Name),
      Math.max(60000, (budget ?? 20000) * 3), 0);
    return record(name, Date.now() - t0, budget);
  }
  // the watch gives up at three times the budget
  const seconds = String(Math.max(60, Math.ceil((budget ?? 200000) * 3 / 1000)));
  const args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path.join(kit, "document.ps1"), "-Action", "watch", "-Path", file,
    "-Where", what, "-Times", seconds, ...Object.entries(extra).flatMap(([k, v]) => [`-${k}`, typeof v === "number" ? String(v) : b64(v)]), ...(WPS ? ["-Wps"] : [])];
  const watch = spawn("powershell", args, { stdio: ["ignore", "pipe", "pipe"] });
  let out = "";
  const lines = new Promise((resolve) => {
    watch.stdout.on("data", (chunk) => { out += chunk; if (/done \d+|timeout/.test(out)) resolve(out); });
    watch.on("exit", () => resolve(out));
  });
  watch.stderr.on("data", (chunk) => log("watch:", String(chunk).trim()));
  await waitFor(`${name}: the watch ready`, async () => out.includes("ready"), 30000, 50);
  const t0 = await trigger();
  const seen = await lines;
  // busy: the end of the last stall after the click (none: the command did not hold the window)
  const stalls = [...seen.matchAll(/stall (\d+) (\d+)/g)].map((m) => Number(m[2])).filter((end) => end > t0);
  // (busy, "done none": the window never stalled, the command took less than a stall's 60 ms: recorded as 0)
  const done = what === "busy" && /done/.test(seen) ? Math.max(t0, ...stalls) : Number((seen.match(/done (\d+)/) ?? [])[1]);
  const shown = (await popupList()).filter((p) => !/插入公式引用/.test(p.title));
  if (shown.length) throw new Error(`${name}: a message box: ${JSON.stringify(shown)}`);
  if (!done) throw new Error(`${name}: the host did not finish (${seen.trim()})`);
  if (done < t0) throw new Error(`${name}: the watch saw a change ${t0 - done} ms before the click`);
  return record(name, done - t0, budget);
}
function record(name, ms, budget) {
  results.push({ name, ms, budget });
  log(`TIME ${name}: ${ms} ms (budget ${budget ?? "none"})`);
  return ms;
}
const clickedAt = (output) => {
  const at = Number((String(output).match(/ at (\d{12,})/) ?? [])[1]);
  if (!at) throw new Error(`no click time in: ${output}`);
  return at;
};
// a Ribbon button or menu item, timed from the click
const button = (name) => async () => clickedAt(await press(name));
const item = (prefix, name) => async () => clickedAt(await menu(prefix, name));
// a command that asks first: timed from the OK
const confirmed = (run) => async () => {
  log(await run());
  const pressed = await waitFor("confirmation", async () => (await popupList("确定")).find((p) => p.pressed), 20000);
  return pressed.at;
};
// an editor write: the editor opened with `opener` and given `latex` (an edit: "+1" added to the formula) before the
// watch starts (a change while it opened ended the watch before the click: the MathType edit read about -2 s), timed
// from its Insert
const editor = (opener, latex) => Object.assign(async () => {
  const t0 = Date.now();
  check(await page.button(INSERT), "pressed insert");
  return t0;
}, {
  prepare: async () => {
    await openEditor(opener);
    await setLatex(latex);
    await sleep(300);
  },
});

export async function budgets() {
  try { await measure(); }
  finally {
    // the add-in's dialog of a failed step closed
    await popupList("取消").catch(() => []);
    // the number format chosen last is what a new document starts with: back to (1.1)
    await menu("编号", "(1.1)").catch((error) => log("number format:", error.message));
    // the insert format the other modes start with (a run cut short by ONLY leaves it at MathType)
    await insertFormat("Word 公式").catch((error) => log("insert format:", error.message));
    // after a failed step: the test document open again instead, so that the run's end can quit the host
    if (current !== doc) {
      await wordOn(doc, "open", { Name: current }, 300000).catch((error) => log("reopen:", error.message));
      await wordOn(current, "close").catch((error) => log("close:", error.message));
    }
  }
}

async function measure() {
  const thesis = path.join(work, "thesis.docx");
  const formulas = path.join(work, "formulas.docx");
  for (const [kind, file] of [["thesis", thesis], ["formulas", formulas]]) {
    if (kind === "thesis" && prepared) { copyFileSync(prepared, file); continue; }
    log(`${kind}:`, writeParts(kind, path.join(work, `${kind}-parts`)));
    log(await wordOn(file, "pack", { Name: path.join(work, `${kind}-parts`) }));
  }
  const on = (file) => (action, opts, timeout) => wordOn(file, action, opts, timeout);
  // one document open at a time: the Ribbon acts on the active window
  const switchTo = async (file, from) => {
    current = file;
    log(await wordOn(file, "open", { Name: from }, 300000));
    await sleep(3000);
    log(await wordOn(from, "close"));
    await sleep(1500);
  };

  // ---------- the thesis ----------
  const t = on(thesis);
  await switchTo(thesis, doc);
  if (!prepared) {
    await insertFormat("MathType");
    log(await t("caret-last"));
    await timed("thesis: LaTeX to MathType (631)", thesis, "end", confirmed(() => menu("LaTeX", "全部 LaTeX 转公式")), {}, true);
    const made = JSON.parse(await t("counts"));
    check(made.objects === 631, `the thesis has 631 MathType objects: ${made.objects}`);
    log(await item("编号", "(1-1)")());
    await sleep(2000);
    await timed("thesis: number all (31)", thesis, "fields", confirmed(() => menu("编号", "为全文行间公式编号")), {}, true);
    const numbered = list(JSON.parse(await t(WPS ? "xnumbers" : "numbers")));
    check(numbered.length === 31, `31 numbers: ${numbered.length}`);
    log(await t("save", {}, 300000));
    copyFileSync(thesis, path.join(work, "thesis-numbered.docx"));
  }
  await insertFormat("Word 公式");
  log(await t("caret-end-of", { Name: "第1章" }));
  await timed("thesis: inline Word equation", thesis, "end", editor("行内公式", "\\frac{a}{b}"));
  await insertFormat("MathType");
  log(await t("caret-end-of", { Name: "第3章" }));
  await timed("thesis: numbered MathType in chapter 3", thesis, "end", editor("编号公式", "x^{2}"));
  await insertFormat("Word 公式");
  log(await t("caret-end-of", { Name: "第3章" }));
  await timed("thesis: numbered Word equation in chapter 3", thesis, "end", editor("编号公式", "y^{2}"));
  await insertFormat("MathType");
  log(await t("caret-last"));
  await timed("thesis: display MathType at the end", thesis, "end", editor("行间公式", "\\sum_{i=1}^{n}i"));
  log(await t("select-object", { Index: 1 }));
  await timed("thesis: edit a MathType object", thesis, "shape", editor("编辑公式", null), { Index: 1 });
  await timed("thesis: update numbers", thesis, "busy", button("更新编号"));
  log(await t("caret-last"));
  await timed("thesis: reference dialog", thesis, "dialog", button("插入引用"), { Name: "插入公式引用" });
  await timed("thesis: insert reference", thesis, "fields", async () => (await popupList("插入")).find((p) => p.pressed).at);
  await timed("thesis: number format", thesis, "text", item("编号", "(1.1)"));
  await timed("thesis: all to Word equations (631)", thesis, "end", confirmed(() => menu("转换", "全部转为 Word 公式")));
  log(await t("save", {}, 300000).catch((error) => error.message));

  // ---------- 200 formulas ----------
  if (only && !only.test("200:")) {
    await switchTo(doc, thesis);
    return report();
  }
  const f = on(formulas);
  await switchTo(formulas, thesis);
  await insertFormat("Word 公式");
  log(await f("caret-last"));
  await timed("200: LaTeX to Word equations", formulas, "end", confirmed(() => menu("LaTeX", "全部 LaTeX 转公式")));
  check(JSON.parse(await f("counts")).equations === 200, "200 Word equations");
  await timed("200: number all (60)", formulas, "fields", confirmed(() => menu("编号", "为全文行间公式编号")));
  await timed("200: number format", formulas, "text", item("编号", "(1-1)"));
  await timed("200: update numbers", formulas, "busy", button("更新编号"));
  log(await f("caret-end-of", { Name: "Chapter 1" }));
  await timed("200: numbered at the start", formulas, "end", editor("编号公式", "u=v"));
  const middle = list(JSON.parse(await f(WPS ? "xnumbers" : "numbers"))).length;
  check(middle === 61, `61 numbers: ${middle}`);
  // (WPS: the caret in the 30th numbered equation; selecting by the saved file's paragraphs does not match WPS's)
  log(await f(WPS ? "caret-in-numbered" : "select-omath", { Index: WPS ? 30 : 100 }));
  await timed("200: edit an equation in the middle", formulas, "end", editor("编辑公式", null));
  await timed("200: all to MathType", formulas, "end", confirmed(() => menu("转换", "全部转为 MathType")));
  await timed("200: all to Word equations", formulas, "end", confirmed(() => menu("转换", "全部转为 Word 公式")));
  await timed("200: all to LaTeX", formulas, "end", confirmed(() => menu("LaTeX", "全部公式转 LaTeX")));
  log(await f("save", {}, 300000));
  await insertFormat("Word 公式");
  // the test document back for the run's end
  await switchTo(doc, formulas);
  report();
}

function report() {
  log("TIMES", JSON.stringify(results));
  const over = results.filter((r) => r.budget != null && r.ms > r.budget);
  check(over.length === 0, `every command within its budget${over.length ? `: over: ${over.map((r) => `${r.name} ${r.ms} > ${r.budget}`).join(", ")}` : ""}`);
}
