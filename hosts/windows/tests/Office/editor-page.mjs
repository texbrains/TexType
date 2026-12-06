// The app's editor window, driven through its test door on the add-ins' pipe (the app started with --test-door):
// keys go through the window's own key path, its buttons are clicked by the window, and its state is read back; no
// global input.
import net from "node:net";
import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import path from "node:path";

// the pipe of this Windows session: \\.\pipe\<pipe_name>-<session id> (product.toml names it)
function pipePath(root) {
  const name = /^pipe_name\s*=\s*"([^"]+)"/m.exec(readFileSync(path.join(root, "product.toml"), "utf8"))[1];
  const session = execFileSync("powershell", ["-NoProfile", "-Command", "(Get-Process -Id $PID).SessionId"], { encoding: "utf8" }).trim();
  return `\\\\.\\pipe\\${name}-${session}`;
}

export class Page {
  constructor(root) { this.path = pipePath(root); this.seq = 0; this.queue = []; this.buffer = Buffer.alloc(0); this.errors = []; }
  async open() {
    this.socket = net.connect(this.path);
    await new Promise((res, rej) => { this.socket.once("connect", res); this.socket.once("error", rej); });
    this.socket.on("data", (data) => {
      this.buffer = Buffer.concat([this.buffer, data]);
      while (this.buffer.length >= 4 && this.buffer.length >= 4 + this.buffer.readUInt32LE(0)) {
        const length = this.buffer.readUInt32LE(0);
        const message = JSON.parse(this.buffer.subarray(4, 4 + length).toString("utf8"));
        this.buffer = this.buffer.subarray(4 + length);
        this.queue.shift()?.(message);
      }
    });
    const welcome = await this.request({ type: "hello", protocol: 2, host: "app", hostVersion: "", addinVersion: "test" });
    if (welcome.type !== "welcome") throw new Error(`the app refused the test client: ${JSON.stringify(welcome)}`);
  }
  request(body) {
    const id = ++this.seq;
    const json = Buffer.from(JSON.stringify({ id, body }), "utf8");
    const length = Buffer.alloc(4);
    length.writeUInt32LE(json.length);
    return new Promise((res, rej) => {
      const timer = setTimeout(() => rej(new Error(`${body.type} ${body.action ?? ""} timed out`)), 20000);
      this.queue.push((message) => { clearTimeout(timer); res(message.body); });
      this.socket.write(Buffer.concat([length, json]));
    });
  }
  // an action in the window; its state after it
  async door(action) {
    const answer = await this.request({ type: "editorTest", ...action });
    if (answer.type !== "editorState") throw new Error(`the test door answered ${JSON.stringify(answer)}`);
    return answer.state;
  }
  state() { return this.door({ action: "state" }); }
  type(text) { return this.door({ action: "keys", keys: text }); }
  end() { return this.door({ action: "keys", keys: "{End}" }); }
  enter() { return this.door({ action: "keys", keys: "{Enter}" }); }
  down() { return this.door({ action: "keys", keys: "{Down}" }); }
  set(latex) { return this.door({ action: "set", latex }); }
  paste(text) { return this.door({ action: "paste", text }); }
  focus(part) { return this.door({ action: "focus", part }); }
  picture(file) { return this.door({ action: "picture", path: file }); }
  // a button by what it does (insert, cancel, source); true once the window has done it
  async button(name) { await this.door({ action: "press", button: name }); return true; }
  // "null" between formulas, else the open formula's LaTeX as it is now
  async openFormula() { const s = await this.state(); return s.open ? JSON.stringify(s.latex) : "null"; }
  async value() { return (await this.state()).latex; }
  close() { this.socket?.destroy(); }
}
