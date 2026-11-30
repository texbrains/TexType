// The app's editor window, driven through the Chrome DevTools Protocol of its WebView2: input is sent to the page
// only (no global keys); the page's formula and buttons are read and pressed through script.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export class Page {
  constructor(t) { this.t = t; this.seq = 0; this.pending = new Map(); this.errors = []; }
  async open() {
    this.ws = new WebSocket(this.t.webSocketDebuggerUrl);
    await new Promise((res, rej) => { this.ws.onopen = res; this.ws.onerror = rej; });
    this.ws.onmessage = ({ data }) => {
      const m = JSON.parse(data);
      if (m.id) { const p = this.pending.get(m.id); this.pending.delete(m.id); if (p) (m.error ? p.rej(new Error(m.error.message)) : p.res(m.result)); return; }
      if (m.method === "Runtime.exceptionThrown") this.errors.push(m.params.exceptionDetails?.exception?.description ?? m.params.exceptionDetails?.text);
      if (m.method === "Runtime.consoleAPICalled" && m.params.type === "error") this.errors.push(m.params.args.map((a) => a.value ?? a.description).join(" "));
    };
    await this.send("Runtime.enable");
  }
  send(method, params = {}) {
    const id = ++this.seq;
    return new Promise((res, rej) => {
      const timer = setTimeout(() => { this.pending.delete(id); rej(new Error(`${method} timed out`)); }, 20000);
      this.pending.set(id, { res: (v) => { clearTimeout(timer); res(v); }, rej: (e) => { clearTimeout(timer); rej(e); } });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
  async eval(expr) {
    const r = await this.send("Runtime.evaluate", { expression: expr, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  }
  async key(key, code, vk, text) {
    await this.send("Input.dispatchKeyEvent", { type: "keyDown", key, code, windowsVirtualKeyCode: vk, text });
    await this.send("Input.dispatchKeyEvent", { type: "keyUp", key, code, windowsVirtualKeyCode: vk });
  }
  async type(text) {
    for (const ch of text) {
      if (/[a-z]/.test(ch)) await this.key(ch, `Key${ch.toUpperCase()}`, ch.toUpperCase().charCodeAt(0), ch);
      else if (/[0-9]/.test(ch)) await this.key(ch, `Digit${ch}`, ch.charCodeAt(0), ch);
      else if (ch === "+") await this.key("+", "Equal", 187, "+");
      else if (ch === "=") await this.key("=", "Equal", 187, "=");
      else if (ch === "/") await this.key("/", "Slash", 191, "/");
      else if (ch === "\\") await this.key("\\", "Backslash", 220, "\\");
      else throw new Error(`no key for ${ch}`);
      await sleep(60);
    }
  }
  end() { return this.key("End", "End", 35); }
  enter() { return this.key("Enter", "Enter", 13, "\r"); }
  down() { return this.key("ArrowDown", "ArrowDown", 40); }
  // the formula the app has open in the window (null between formulas); the page's visibility does not follow the
  // hidden window
  openFormula() { return this.eval("window.__TAURI__.core.invoke('editor_input').then((v) => JSON.stringify(v))"); }
  value() { return this.eval("document.querySelector('math-field')?.value ?? null"); }
  button(re) { return this.eval(`(() => { const b = [...document.querySelectorAll('button')].find((b) => ${re}.test(b.textContent.trim())); if (!b) return false; b.click(); return true; })()`); }
}
