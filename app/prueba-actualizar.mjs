// La actualización de punta a punta: baja, comprueba la firma, se instala al reabrir y conserva los datos.
// Uso: node prueba-actualizar.mjs <exe de prueba, versión 1> <exe de prueba, versión 2>
import { spawn, execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync, copyFileSync, existsSync, rmSync } from "node:fs";
import { generateKeyPairSync } from "node:crypto";
import { tmpdir } from "node:os";
import { join } from "node:path";
import http from "node:http";
import assert from "node:assert/strict";
import { pack } from "./firmar.mjs";

const [, , one, two] = process.argv, dir = mkdtempSync(join(tmpdir(), "7o-act-")), exe = join(dir, "7 Oriente POS.exe");
copyFileSync(one, exe);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), log = () => (existsSync(join(dir, "datos/actualizaciones.log")) ? readFileSync(join(dir, "datos/actualizaciones.log"), "utf8").trim().split("\n").at(-1).slice(18) : "");
let files = {};
const server = http.createServer((q, r) => { const f = files[q.url.slice(1)]; if (f === "colgado") return; if (!f) r.statusCode = 404; r.end(f); }).listen(0, "127.0.0.1"); await sleep(100);
const port = 9950, env = { ...process.env, PUERTO_7O: port, ORIGEN_7O: `http://127.0.0.1:${server.address().port}/` };
const running = () => execFileSync("tasklist", ["/fo", "csv", "/nh", "/fi", "imagename eq 7 Oriente POS.exe"]).toString().split("\r\n").filter((l) => l.includes("7 Oriente")).map((l) => l.split('","')[1]);
async function open(fn, extra = {}) {
  spawn(exe, { env: { ...env, ...extra }, detached: true }).unref();
  let t; for (let i = 0; !t; i++) { if (i > 150) throw new Error("no abrió: " + log()); await sleep(100); t = (await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json()).catch(() => [])).find((x) => x.url.startsWith("http://app.localhost")); }
  const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise((r) => (ws.onopen = r));
  const js = (expression) => new Promise((ok) => { ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id) ok(d.result.result.value); }; ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression, returnByValue: true } })); });
  const api = (path, body = {}) => js(`(() => { const r = new XMLHttpRequest(); r.open("POST", "/api/${path}", false); r.send(${JSON.stringify(JSON.stringify(body))}); return JSON.parse(r.responseText); })()`);
  await sleep(1500); const out = await fn(api, js); for (const pid of running()) execFileSync("taskkill", ["/f", "/pid", pid]); await sleep(900); return out;
}
const version = async (api) => (await api("estado")).version;
try {
  const v1 = await open(async (api) => { const s = await api("_leer"); s.tables[0].name = "Mesa mía"; await api("_poner", s); return version(api); }); console.log("1 instalada", v1, "|", log());
  const next = "2099.01.01.0000", good = pack(readFileSync(two), next);
  const bad = Buffer.from(good); bad[bad.length - 9] ^= 1;
  const cases = { manipulada: bad, "firmada por otro": pack(readFileSync(two), next, generateKeyPairSync("rsa", { modulusLength: 3072 }).privateKey), "vieja disfrazada de nueva": pack(readFileSync(two), "2000.01.01.0000"), cortada: good.subarray(0, 900000) };
  for (const [name, file] of Object.entries(cases)) { files = { "version.txt": next, "7oriente.update": file }; await open(async () => {}); assert.ok(!existsSync(join(dir, "datos/actualizacion.update"))); assert.equal(await open(version), v1); console.log("2", name + ": rechazada |", log()); }
  files = { "version.txt": "colgado" }; const t0 = Date.now(); await open(async () => {}); console.log("3 servidor colgado: abre igual,", Date.now() - t0 - 2400, "ms");
  files = { "version.txt": next + "\n", "7oriente.update": good };
  const bar = await open(async (api, js) => { await sleep(1200); assert.equal(await version(api), v1);
    await js(`document.querySelector(".splash")?.click()`); await sleep(300);
    await js(`(() => { const set = (s, v) => { const e = document.querySelector(s); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(e, v); e.dispatchEvent(new Event("input", { bubbles: true })); }; set("input[autocomplete=username]", "admin"); set("input[type=password]", "1234"); })()`); await sleep(100);
    await js(`document.querySelector("form .btn-big").click()`); await sleep(700); return js(`document.querySelector(".notice[role=status]")?.innerText`); });
  console.log("4 aviso fijo:", bar); assert.match(bar, /Actualización lista/);
  assert.ok(existsSync(join(dir, "datos/actualizacion.update")));
  const [v2, table] = await open(async (api) => [await version(api), (await api("_leer")).tables[0].name]); console.log("5 al reabrir:", v2, table, "|", log()); assert.equal(v2, next); assert.equal(table, "Mesa mía");
  assert.ok(existsSync(join(dir, "7 Oriente POS.anterior")) && existsSync(join(dir, "datos/antes-de-actualizar.db")));
  writeFileSync(join(dir, "datos/actualizacion.update"), bad); assert.equal(await open(version), next); console.log("6 archivo dañado ya en la carpeta: abre igual |", log());
  console.log("ACTUALIZACIÓN OK");
} finally { for (const pid of running()) execFileSync("taskkill", ["/f", "/pid", pid]); server.closeAllConnections(); server.close(); await sleep(500); rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); }
