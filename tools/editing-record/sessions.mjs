// The typing sessions: one per rule of ui/kernel/EDITING.md §6 and of typing (scripted), and random ones from a fixed
// seed over corpus formulas. A session is a formula, where the caret starts (its end or its start) and the keys.

/** A small seeded generator (mulberry32), so the random sessions are the same every run. */
function generator(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const type = (text) => [...text];

const SCRIPTED = [
  ["letters", "", type("abc")],
  ["digits and operators", "", type("2x+3=y")],
  ["superscript", "", [...type("x^2"), "ArrowRight", ...type("+1")]],
  ["subscript", "", [...type("a_i"), "ArrowRight", ...type("b")]],
  ["fraction slash", "", [...type("1/2"), "ArrowRight", ...type("+x")]],
  ["fraction of a group", "", [...type("(a+b)/c")]],
  ["parentheses", "", type("(x+1)")],
  ["brackets and bars", "", type("[a]|b|{c}")],
  ["command frac", "", [...type("\\frac"), " ", ...type("1"), "Tab", ...type("2")]],
  ["command sqrt", "", [...type("\\sqrt"), " ", ...type("x")]],
  ["command alpha", "", [...type("\\alpha"), " ", ...type("+\\beta"), " "]],
  ["greek by name", "", type("alpha+beta")],
  ["functions", "", type("sinx+cos y")],
  ["integral", "", [...type("\\int"), " ", ...type("f(x)dx")]],
  ["sum with limits", "", [...type("\\sum"), " ", ...type("_i"), "ArrowRight", ...type("^n"), "ArrowRight", ...type("a_i")]],
  ["backspace letters", "x+yz", ["Backspace", "Backspace", "Backspace"]],
  ["backspace into structure", "\\frac{a}{b}", ["Backspace", "Backspace", "Backspace", "Backspace"]],
  ["backspace script", "x^{2}", ["Backspace", "Backspace", "Backspace"]],
  ["delete forward", "a+b", ["Home", "Home", "Delete", "Delete"]],
  ["select and type", "a+b+c", ["Shift+ArrowLeft", "Shift+ArrowLeft", ...type("x")]],
  ["select and delete", "a+b+c", ["Shift+ArrowLeft", "Shift+ArrowLeft", "Backspace"]],
  ["empty slot typing", "\\frac{\\placeholder{}}{\\placeholder{}}", ["Home", "Home", "ArrowRight", ...type("1"), "Tab", ...type("2")]],
  ["space", "", [...type("a"), " ", ...type("b")]],
  ["text", "", [...type("\\text"), " ", ...type("ab c"), "ArrowRight", ...type("x")]],
  ["matrix tab", "\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}", ["Home", "Home", "ArrowRight", "Tab", "Tab", "Tab", "Tab", ...type("e")]],
  ["cases enter", "\\begin{cases}x&a\\end{cases}", ["ArrowLeft", "Enter", ...type("y")]],
  ["ampersand", "\\begin{aligned}a&=b\\end{aligned}", ["ArrowLeft", ...type("&")]],
  ["differential", "", type("\\int f dx")],
  ["upright function name", "", type("lim x")],
];

const ALPHABET = [..."abxyz0123+-=()^_/|,.", " ", "\\", "Backspace", "Delete", "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Tab", "Shift+ArrowLeft", "Shift+ArrowRight", "Home", "End"];

export function sessions(corpus) {
  const out = SCRIPTED.map(([name, latex, keys]) => ({ name, latex, from: "end", keys }));
  const random = generator(20261205);
  const formulas = [...new Set(corpus)].filter((s) => s.length < 60);
  for (let i = 0; i < 300; i++) {
    const latex = formulas[Math.floor(random() * formulas.length)];
    const keys = Array.from({ length: 10 }, () => ALPHABET[Math.floor(random() * ALPHABET.length)]);
    out.push({ name: `random ${i}`, latex, from: random() < 0.5 ? "end" : "start", keys });
  }
  return out;
}
