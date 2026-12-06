// Typing sessions recorded from today's editor (the TypeScript editor page, built: npm run build:ui) in a headless
// browser, for the Rust editing core's replay (core/editing, tests/typing.rs). Keys go in through the DevTools
// protocol as the user's keys would (test tooling only); after every key the formula's LaTeX, the selection, the
// caret's level and the input mode are stored. Node built-in modules only.
//   node tools/editing-record/record.mjs --browser <chrome or msedge>  ->  testing/corpus/editing/typing.jsonl
// Only for the move of the editor to Rust; removed with the TypeScript editor.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { sessions } from "./sessions.mjs";
import { close, evaluate, openFormula, press, root, settle, STATE } from "./page.mjs";

const out = [];
for (const session of sessions(JSON.parse(readFileSync(join(root, "testing/corpus/tex-layout/svg-extra-cm.jsonl"), "utf8").replace(/\n(?=.)/g, ",\n").replace(/^/, "[").replace(/,?\s*$/, "]")).map((r) => r.source).filter(Boolean))) {
  await openFormula(session.latex);
  await settle();
  // the caret where the session starts: the formula's end (as opened), or its start
  const start = await evaluate(STATE);
  if (!start) continue;
  if (session.from === "start") await press("Home"), await press("Home");
  const steps = [await evaluate(STATE)];
  for (const key of session.keys) {
    await press(key);
    steps.push(await evaluate(STATE));
  }
  out.push(JSON.stringify({ name: session.name, latex: session.latex, from: session.from, keys: session.keys, steps }));
}
writeFileSync(join(root, "testing/corpus/editing/typing.jsonl"), out.join("\n") + "\n");
console.log(`${out.length} sessions recorded`);
close();
