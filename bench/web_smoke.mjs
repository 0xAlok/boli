#!/usr/bin/env node
// Headless-Chromium smoke test for web/: serves the demo, "records" a fixture
// WAV through Chrome's fake audio capture device, and checks the transcript.
//
// Usage: node bench/web_smoke.mjs <fixture.wav> [screenshot.png]
import { spawn } from "node:child_process";
import { writeFileSync } from "node:fs";

const fixture = process.argv[2];
const shot = process.argv[3] || "/tmp/opencode/boli-web-smoke.png";
if (!fixture) { console.error("usage: web_smoke.mjs <fixture.wav> [screenshot.png]"); process.exit(2); }

const server = spawn("python3", ["-m", "http.server", "8977", "--bind", "127.0.0.1", "--directory", "web"],
  { stdio: "ignore" });
const chrome = spawn("chromium", [
  "--headless=new", "--remote-debugging-port=9223", "--disable-gpu",
  "--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream",
  `--use-file-for-fake-audio-capture=${fixture}`,
  "--autoplay-policy=no-user-gesture-required", "about:blank",
], { stdio: "ignore" });

const sleep = ms => new Promise(r => setTimeout(r, ms));
async function cleanup(code) {
  try { chrome.kill("SIGKILL"); } catch {}
  try { server.kill("SIGKILL"); } catch {}
  process.exit(code);
}

let ws;
try {
  let targets;
  for (let i = 0; i < 40; i++) {
    try { targets = await (await fetch("http://127.0.0.1:9223/json/list")).json(); break; }
    catch { await sleep(500); }
  }
  if (!targets) throw new Error("devtools endpoint never came up");
  const page = targets.find(t => t.type === "page") || targets[0];
  ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });

  let nextId = 1;
  const pending = new Map();
  ws.onmessage = ev => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) { pending.get(msg.id)(msg); pending.delete(msg.id); }
  };
  const send = (method, params = {}) => new Promise(res => {
    const id = nextId++;
    pending.set(id, res);
    ws.send(JSON.stringify({ id, method, params }));
  });
  const evalJs = async expression => {
    const r = await send("Runtime.evaluate", { expression, returnByValue: true });
    if (r.result?.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 400));
    return r.result?.result?.value;
  };
  const poll = async (fn, timeoutMs, label) => {
    const end = Date.now() + timeoutMs;
    while (Date.now() < end) {
      if (await fn()) return true;
      await sleep(500);
    }
    throw new Error("timed out waiting for " + label);
  };

  await send("Page.enable");
  await send("Runtime.enable");
  await send("Page.navigate", { url: "http://127.0.0.1:8977/" });
  await poll(async () => (await evalJs("document.getElementById('status').textContent.includes('Ready (WebAssembly)')")) === true,
    60000, "wasm ready");

  await evalJs("document.getElementById('record').click()");
  await poll(async () => (await evalJs("document.getElementById('status').textContent.includes('Listening')")) === true,
    30000, "listening state (model download + mic)");
  await sleep(6000); // fake device plays the fixture loop
  await evalJs("document.getElementById('record').click()");
  await poll(async () => (await evalJs("document.getElementById('status').textContent.includes('Transcript ready')")) === true,
    180000, "transcript ready");
  const text = await evalJs("document.getElementById('out').textContent");
  const shotMsg = await send("Page.captureScreenshot", { format: "png" });
  if (shotMsg.result?.data) writeFileSync(shot, Buffer.from(shotMsg.result.data, "base64"));

  if (!text.includes("writing for other people")) {
    console.error("FAIL: unexpected transcript:", text);
    await cleanup(1);
  }
  console.log("PASS: transcript:", text.trim());
  console.log("screenshot:", shot);
  ws.close();
  await cleanup(0);
} catch (err) {
  console.error("FAIL:", err.message);
  try { ws?.close(); } catch {}
  await cleanup(1);
}
