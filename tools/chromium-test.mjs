#!/usr/bin/env node
// Start a Chromium-based browser (fresh profile, Wayland) and open its file chooser through DevTools.
//   node chromium-test.mjs BROWSER PROFILE_DIR open|save|folder
import { spawn } from "node:child_process";
const [browser, profile, mode] = process.argv.slice(2);
const port = 9339;
import { writeFileSync, mkdirSync } from "node:fs";
mkdirSync(profile, { recursive: true });
writeFileSync(`${profile}/page.html`, "<title>Chromium parent</title><input type=file id=f multiple>");
const page = `file://${profile}/page.html`;
const b = spawn(browser, [`--user-data-dir=${profile}`, `--remote-debugging-port=${port}`, "--no-first-run", "--no-default-browser-check",
  "--ozone-platform=wayland", "--disable-features=Translate", page], { stdio: "ignore" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let target;
for (let i = 0; i < 60 && !target; i++) {
  await sleep(500);
  try { target = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page"); } catch {}
}
if (!target) { console.log("CHROMIUM: no DevTools"); b.kill(); process.exit(1); }
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r));
let id = 0; const waiting = new Map();
ws.addEventListener("message", (e) => { const m = JSON.parse(e.data); if (m.id && waiting.has(m.id)) { waiting.get(m.id)(m); waiting.delete(m.id); } });
const send = (method, params = {}) => new Promise((r) => { id++; waiting.set(id, r); ws.send(JSON.stringify({ id, method, params })); });
const evaluate = (expression, awaitPromise = false) => send("Runtime.evaluate", { expression, userGesture: true, awaitPromise, returnByValue: true });
await sleep(1500);
let res;
if (mode === "open") {
  await evaluate("document.getElementById('f').click()");
  for (let i = 0; i < 120; i++) {
    await sleep(500);
    const r = await evaluate("Array.from(document.getElementById('f').files).map(f => f.name).join(',')");
    if (r.result?.result?.value) { res = r.result.result.value; break; }
  }
} else if (mode === "save") {
  const r = await evaluate("showSaveFilePicker({suggestedName: 'from-chromium.txt'}).then(async h => { const w = await h.createWritable(); await w.write('hi'); await w.close(); return h.name; }, e => 'error: ' + e)", true);
  res = r.result?.result?.value ?? JSON.stringify(r);
} else {
  const r = await evaluate("showDirectoryPicker().then(h => h.name, e => 'error: ' + e)", true);
  res = r.result?.result?.value ?? JSON.stringify(r);
}
console.log("CHROMIUM result:", res);
b.kill();
process.exit(0);
