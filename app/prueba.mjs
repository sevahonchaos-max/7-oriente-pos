// Recorre un turno completo en el programa, copiado a una carpeta temporal (no toca tus datos).
// Antes: cargo build --profile prueba --features prueba
// Uso: node prueba.mjs [carpeta-para-capturas]
import { spawn } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, readdirSync, renameSync, writeFileSync, copyFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";

const here = dirname(fileURLToPath(import.meta.url));

const page = "http://app.localhost/";
const shots = process.argv[2];
if (shots) mkdirSync(shots, { recursive: true });
let profile = mkdtempSync(join(tmpdir(), "7oriente-"));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let app, ws;
let seq = 0; const wait = new Map(); const errors = []; const network = [];
async function start() {
  const port = 9300 + Math.floor(Math.random() * 600);
  app = spawn(join(profile, "7oriente.exe"), { env: { ...process.env, PUERTO_7O: port } });
  let target;
  for (let i = 0; !target; i++) {
    if (i > 100) throw new Error("El programa no abrió");
    await sleep(100); target = (await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json()).catch(() => [])).find((x) => x.type === "page" && x.url.startsWith(page));
  }
  ws = new WebSocket(target.webSocketDebuggerUrl); await new Promise((r) => (ws.onopen = r)); ws.onmessage = receive;
  for (const d of ["Page", "Runtime", "Network"]) await cdp(d + ".enable");
  await size(1440, 900);
}
async function stop() { if (!app || app.exitCode !== null || app.signalCode) return; const end = new Promise((r) => app.on("exit", r)); app.kill(); await end; await sleep(700); }
function receive({ data }) {
  const m = JSON.parse(data);
  if (m.id) { const [ok, bad] = wait.get(m.id); m.error ? bad(new Error(m.error.message)) : ok(m.result); }
  if (m.method === "Runtime.exceptionThrown") errors.push(m.params.exceptionDetails.exception?.description);
  if (m.method === "Runtime.consoleAPICalled" && m.params.type === "error") errors.push(m.params.args.map((a) => a.value ?? a.description).join(" "));
  if (m.method === "Network.requestWillBeSent" && /^http/.test(m.params.request.url) && !m.params.request.url.startsWith(page)) network.push(m.params.request.url);
  if (m.method === "Page.javascriptDialogOpening") cdp("Page.handleJavaScriptDialog", { accept: true });
}
const cdp = (method, params = {}) => new Promise((ok, bad) => { wait.set(++seq, [ok, bad]); ws.send(JSON.stringify({ id: seq, method, params })); });
const js = async (expression) => {
  const r = await cdp("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description);
  return r.result.value;
};
const size = (width, height) => cdp("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
const shot = async (name) => { if (shots) writeFileSync(join(shots, name + ".png"), Buffer.from((await cdp("Page.captureScreenshot")).data, "base64")); };
// Solo existen en la versión de prueba: leen y reemplazan los datos
const api = (path, body = {}) => js(`(() => { const r = new XMLHttpRequest(); r.open("POST", "/api/${path}", false); r.send(${JSON.stringify(JSON.stringify(body))}); return JSON.parse(r.responseText); })()`);
const db = () => api("_leer"), put = (s) => api("_poner", s);
const act = (name, ...args) => api("accion", { name, args });
const text = (sel) => js(`document.querySelector(${JSON.stringify(sel)})?.innerText`);
const pesos = (s) => Number(s.replace(/[^\d-]/g, ""));

// Clic real con el ratón: falla si el botón está tapado, deshabilitado o fuera de pantalla.
async function click(label, scope = "body") {
  const p = await js(`(() => {
    const el = [...document.querySelectorAll(${JSON.stringify(scope)} + " button")].find((b) => (b.innerText.trim() || b.ariaLabel) === ${JSON.stringify(label)} || b.ariaLabel === ${JSON.stringify(label)});
    if (!el) return "no existe"; if (el.disabled) return "deshabilitado";
    el.scrollIntoView({ block: "center" });
    const r = el.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2;
    const top = document.elementFromPoint(x, y);
    return el.contains(top) ? { x, y } : "tapado por " + top?.className;
  })()`);
  assert.equal(typeof p, "object", `Botón "${label}" en ${scope}: ${p}`);
  for (const type of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type, ...p, button: "left", clickCount: 1 });
  await sleep(80);
}
async function type(sel, value) {
  for (let i = 0; i < 40 && !(await js(`!!document.querySelector(${JSON.stringify(sel)})`)); i++) await sleep(50);
  await js(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); e.focus(); e.select(); })()`);
  await cdp("Input.insertText", { text: String(value) }); await sleep(40);
}
async function login(user, password = "1234") { await type("input[autocomplete=username]", user); await type("input[type=password]", password); await click("Entrar"); await sleep(400); }
// Al recargar siempre se vuelve a pedir la clave
async function load(password) { await cdp("Page.navigate", { url: page }); await sleep(500); await click("Continuar"); await login("admin", password); }
const pick = (sel, value) => js(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(e, ${JSON.stringify(value)}); e.dispatchEvent(new Event("change", { bubbles: true })); })()`);
const lastLog = async (action) => (await db()).logs.filter((l) => l.action === action).at(-1);
// La pregunta de impresión llega cuando termina la animación de la mesa.
async function noPrint() {
  for (let i = 0; ; i++) { try { return await click("No imprimir", "#root dialog"); } catch (e) { if (i > 30) throw e; await sleep(100); } }
}

try {
  copyFileSync(process.env.EXE || join(here, "target/prueba/7oriente.exe"), join(profile, "7oriente.exe"));
  await start(); await shot("00-inicio");
  await click("Continuar"); await shot("01-entrada");
  await assert.rejects(click("admin"), /no existe/); await login("admin", "mala"); await login("admin");
  let s = await db(); assert.deepEqual(s.logs.map((l) => [l.action, l.review]), [["login_failed", true], ["login", false]]);
  assert.ok(s.users.every((u) => u.password.startsWith("pbkdf2$"))); // ninguna clave queda escrita
  assert.ok(!JSON.stringify(await js("window.fetch('/api/estado', { method: 'POST', body: '{}' }).then((r) => r.json())")).includes("pbkdf2"));
  await load();

  // De fábrica no trae ejemplos, y con todo vacío ninguna pantalla falla
  s = await db(); for (const k of ["products", "schedules", "reservations", "sales", "sessions", "cashRegisters", "notifications"]) assert.deepEqual(s[k], [], k);
  assert.deepEqual(s.users.map((u) => u.full_name), ["Administrador", "Empleado 1"]); assert.deepEqual(s.tables.map((x) => [x.name, x.hourly_rate]), [1, 2, 3, 4].map((n) => ["Mesa " + n, 6000]));
  await click("Inventario", "nav"); assert.match(await text("main"), /Todavía no hay productos/);
  await click("Caja", "nav"); await type("form input", 1000); await click("Siguiente"); assert.match(await text("main"), /No hay productos que contar/); await click("Abrir caja", "form"); await noPrint();
  await click("Venta directa", "nav"); assert.match(await text("main"), /No hay productos/);

  // Tutorial: recorre las pantallas en orden, se ve entero y no cambia ningún dato
  const audit = () => js(`(() => {
    const cv = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
    const rgb = (c, under) => { cv.fillStyle = under || "#000"; cv.fillRect(0, 0, 1, 1); cv.fillStyle = c; cv.fillRect(0, 0, 1, 1); return [...cv.getImageData(0, 0, 1, 1).data].slice(0, 3); };
    const lum = (c) => { const [r, g, b] = c.map((v) => (v /= 255) <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
    const bad = [];
    if (document.documentElement.scrollWidth > innerWidth) bad.push("desborde horizontal " + document.documentElement.scrollWidth);
    for (const el of document.querySelectorAll("#root *")) {
      const r = el.getBoundingClientRect(), cs = getComputedStyle(el);
      if (!r.width || cs.visibility === "hidden" || el.closest("svg, .toasts") || el.disabled || el.closest(":disabled")) continue;
      if (el.matches("button, select, input:not([type=checkbox])") && r.height < 38) bad.push("bajo " + Math.round(r.height) + "px: " + (el.innerText || el.ariaLabel));
      if (![...el.childNodes].some((n) => n.nodeType === 3 && n.data.trim())) continue;
      if (el.scrollWidth > el.clientWidth + 1 && cs.display !== "inline" && !el.closest(".ticket")) bad.push("texto cortado: " + el.innerText);
      let p = el, bg = null; while (p && !bg) { const b = getComputedStyle(p).backgroundColor; if (b !== "rgba(0, 0, 0, 0)") bg = b; p = p.parentElement; }
      const a = lum(rgb(cs.color)), b = lum(rgb(bg || "#fff")), k = (Math.max(a, b) + .05) / (Math.min(a, b) + .05);
      if (k < 4.5) bad.push("contraste " + k.toFixed(1) + ": " + el.innerText.slice(0, 40));
    }
    return [...new Set(bad)];
  })()`);
  await click("Configuración", "nav"); await click("Tutorial", "main"); const untouched = await db(); await click("Empezar tutorial", "main");
  const visited = [];
  for (let i = 1; i <= 10; i++) {
    assert.match(await text(".tour"), new RegExp("^" + i + " de 10"));
    visited.push((await text("nav [aria-current]")).trim() + ((await text("main h1")) === "Configuración" ? "/" + (await text("main .seg [aria-pressed=true]")) : ""));
    for (const [w, hgt] of [[390, 844], [1024, 768], [1440, 900]]) {
      await size(w, hgt); await sleep(400); assert.deepEqual(await audit(), [], `tutorial ${i} a ${w}`);
      assert.ok(await js(`(() => { const r = document.querySelector(".tour").getBoundingClientRect(); return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; })()`), `tutorial ${i} fuera de pantalla a ${w}`);
      if (i === 6) await shot("tutorial-" + w);
    }
    if (i === 3) { await click("Atrás", ".tour"); await click("Siguiente", ".tour"); }
    await click(i === 10 ? "Terminar" : "Siguiente", ".tour");
  }
  assert.deepEqual(visited, ["Configuración/Usuarios", "Inventario", "Tarifas", "Configuración/Impresión", "Caja", "Mesas", "Venta directa", "Historial", "Caja", "Configuración/Datos"]);
  assert.equal(await text(".tour"), undefined); assert.deepEqual(await db(), untouched);
  await click("Tutorial", "main"); await click("Empezar tutorial", "main"); await click("Salir", ".tour"); assert.equal(await text(".tour"), undefined);

  // Datos para el resto de la prueba
  s = await db(); s.currentCashRegisterId = null; s.cashRegisters = []; s.logs = []; s.users[1].full_name = "Camila Rojas"; s.tables[2].hourly_rate = 7000; s.tables[3].hourly_rate = 9000;
  s.products = [["Cerveza", 2200, 48, 15], ["Agua mineral 500cc", 1200, 30, 10], ["Bebida cola 350cc", 1500, 12, 15], ["Papas fritas", 2500, 20, 10], ["Maní salado", 1800, 9, 15]].map(([name, price, stock, low], i) => ({ id: "p" + i, name, category: i < 3 ? "Bebidas" : "Snacks", price, stock, low_stock_threshold: low }));

  // Traspaso: una copia hecha con la versión web, con sus claves sin proteger y el violeta de fábrica
  s.users.forEach((u) => { u.password = "1234"; delete u.factory; });
  s.appSettings.primary_color = "#7C6FEF"; s.schedules = []; s.products[0].name = "Producto antiguo";
  const setFile = async (path) => { const { root } = await cdp("DOM.getDocument"); const { nodeId } = await cdp("DOM.querySelector", { nodeId: root.nodeId, selector: "input[type=file]" }); await cdp("DOM.setFileInputFiles", { nodeId, files: [path] }); await sleep(1500); };
  const oldCopy = join(profile, "web.json"); writeFileSync(oldCopy, JSON.stringify({ version: "2026", state: s }));
  await click("Configuración", "nav"); await click("Datos", "main"); await setFile(oldCopy); await login("admin");
  assert.ok((await db()).users.every((u) => u.password.startsWith("pbkdf2$") && u.factory));
  assert.equal((await db()).products[0].name, "Producto antiguo");
  assert.equal(await js(`document.documentElement.style.getPropertyValue("--primary")`), "#1F7A54");

  // Abrir caja
  await click("Abrir caja"); await type("form input", 50000); await shot("02-abrir-caja");
  await click("Siguiente"); await click("Abrir caja", "form"); await shot("03-boleta"); await noPrint();
  s = await db();
  assert.equal(s.cashRegisters[0].initial_cash, 50000);
  assert.equal(s.cashRegisters[0].initial_inventory_snapshot[0].name, "Producto antiguo");

  // Iniciar mesa y simular una hora de juego
  await click("Mesas", "nav"); await click("Iniciar", ".tcard:nth-child(1)");
  await click("Iniciar", ".tcard:nth-child(2)"); await noPrint(); await sleep(100); await noPrint(); // ninguna de las dos boletas se pierde
  await click("Pausar", ".tcard:nth-child(2)");
  s = await db(); s.tables[0].started_at = new Date(Date.now() - 3600e3).toISOString();
  await put(s); await load();
  await shot("04-mesas");

  // Vender a la mesa, mover la cuenta y cobrar
  await js(`document.querySelector(".tcard-open").click()`); await sleep(80); await shot("05-cuenta");
  await click("Vender", ".panel"); await click("Agregar Agua mineral 500cc", ".panel"); await click("Agregar Agua mineral 500cc", ".panel"); await shot("06-vender");
  await click("Agregar a la cuenta", ".panel");
  await click("Mover", ".panel"); await click("Mover cuenta", ".panel"); await noPrint();
  s = await db();
  assert.equal(s.tables[0].status, "free"); assert.equal(s.tables[2].status, "active");
  assert.equal(s.products[1].stock, 28);

  // No se puede cerrar caja con mesas abiertas
  await click("Caja", "nav"); await assert.rejects(click("Cerrar caja"), /deshabilitado/); await shot("07-caja-bloqueada");

  // Lo mostrado al cobrar es exactamente lo cobrado, aunque pasen los segundos
  await click("Mesas", "nav"); await click("Cobrar", ".tcard:nth-child(3)"); await shot("08-cobrar");
  const shown = pesos(await text("dialog .bill-total dd")); await sleep(2200);
  await click("Cobrar " + (await text("dialog .btn-big")).replace("Cobrar ", ""), "dialog"); await noPrint();
  s = await db();
  assert.equal(s.sales[0].total, shown);
  assert.ok(Number.isInteger(shown) && Math.abs(shown - (6000 + 2400)) < 60, "1 h jugada en la mesa de $6.000 + 2 aguas: " + shown);
  await click("Cobrar", ".tcard:nth-child(2)"); await js(`document.querySelector("dialog .btn-big").click()`); await sleep(80); await noPrint();

  // Venta directa: el carrito se vacía, un segundo toque no repite la venta
  await click("Venta directa", "nav"); await click("Agregar Papas fritas"); await shot("09-venta-directa");
  await click("Cobrar", ".sell"); await noPrint();
  await assert.rejects(click("Cobrar", ".sell"), /deshabilitado/);
  s = await db(); assert.equal(s.sales.length, 3); assert.equal(s.sales[2].total, 2500);

  // Reserva y aviso
  await click("Reservas", "nav"); await click("Nueva reserva"); await type("dialog input", "Pedro Soto"); await shot("10-reserva"); await click("Guardar reserva", "dialog");
  s = await db(); assert.equal(s.reservations[0].reservation_date, await js(`new Date().toLocaleDateString("sv-SE")`));
  await click("Avisos", "nav"); await type("main input", "Mañana llega la tiza"); await click("Publicar");

  // Contraste, desbordes y tamaño táctil en todas las vistas, temas y anchos
  await click("Mesas", "nav"); await click("Iniciar", ".tcard:nth-child(1)"); await noPrint();
  const views = ["Mesas", "Caja", "Venta directa", "Inventario", "Reservas", "Tarifas", "Avisos", "Historial", "Configuración"];
  const problems = [];
  for (const theme of ["dark", "light"]) {
    await size(1440, 900);
    await click("Configuración", "nav"); await click("Apariencia", "main"); await click(theme === "dark" ? "Oscuro" : "Claro", "main");
    for (const [w, hgt] of [[1440, 900], [1024, 768], [390, 844]]) {
      await size(w, hgt);
      for (const v of views) {
        await js(`[...document.querySelectorAll("nav button")].find((b) => b.innerText.trim() === ${JSON.stringify(v)}).click()`); await sleep(60);
        const subs = v === "Configuración" ? ["Usuarios", "Impresión", "Apariencia", "Datos", "Tutorial"] : [null];
        for (const sub of subs) {
          if (sub) await click(sub, "main");
          await js("scrollTo(0, 0)");
          problems.push(...(await audit()).map((p) => `${theme} ${w} ${sub || v}: ${p}`));
          await shot(`${theme}-${w}-${(sub || v).toLowerCase().replace(" ", "-")}`);
        }
      }
      await js(`[...document.querySelectorAll("nav button")][0].click()`); await sleep(60);
      await js(`document.querySelector(".tcard-open").click()`); await sleep(80);
      problems.push(...(await audit()).map((p) => `${theme} ${w} panel: ${p}`)); await shot(`${theme}-${w}-panel`);
      await click("Cerrar panel");
    }
  }
  assert.deepEqual(problems, []);
  await size(1440, 900);

  // Papel: una sola página y sin cortar columnas, en 80 y 58 mm
  await click("Configuración", "nav"); await click("Impresión", "main"); await click("Por Windows", "main");
  await js("window.print = () => { window.printed = (window.printed || 0) + 1 }");
  for (const w of ["80 mm", "58 mm"]) {
    await click(w, "main"); await click("Imprimir prueba"); await cdp("Emulation.setEmulatedMedia", { media: "print" });
    const m = await js(`(() => { const r = document.querySelector("#print-root"), p = document.querySelector("#print-text"), rg = document.createRange(); rg.selectNodeContents(p);
      return { text: rg.getBoundingClientRect().width, box: p.clientWidth, doc: document.documentElement.scrollHeight, root: r.offsetHeight }; })()`);
    assert.ok(m.text <= m.box + 1, `${w}: el texto (${m.text}) no cabe en ${m.box}`);
    assert.ok(m.root < 600, `${w}: boleta de ${m.root}px`);
    await cdp("Emulation.setEmulatedMedia", { media: "" });
  }
  assert.equal(await js("window.printed"), 2);

  // Tramos en la app: dos horas de juego con descuento en la primera
  const hhmm = (ms) => new Date(ms).toTimeString().slice(0, 5);
  s = await db(); s.tables[0].started_at = new Date(Date.now() - 7200e3).toISOString();
  s.schedules = [{ id: "x", scope: "global", table_id: null, days_of_week: [0, 1, 2, 3, 4, 5, 6], start_time: hhmm(Date.now() - 4 * 3600e3), end_time: hhmm(Date.now() - 3600e3), kind: "discount", percent: 20, active: true }];
  await put(s); await load();
  const money = async () => pesos(await text(".tcard:nth-child(1) .tcard-money"));
  const near = (a, b) => assert.ok(Math.abs(a - b) < 60, `${a} no es cerca de ${b}`);
  await click("Pausar", ".tcard:nth-child(1)"); const fair = await money(); near(fair, 4800 + 6000);
  await click("Tarifas", "nav"); await shot("13-forma-de-cobro"); await click("Todo a la tarifa del cobro", "main");
  await click("Mesas", "nav"); near(await money(), 12000);
  await click("Tarifas", "nav"); await click("Cada tramo a su tarifa", "main"); await click("Eliminar horario", "main");
  await click("Mesas", "nav"); assert.equal(await money(), fair); // lo ya jugado no cambia si se borra el horario
  await click("Cobrar", ".tcard:nth-child(1)"); await shot("14-cobro-por-tramos"); await click("Volver", "dialog");

  // Con las animaciones apagadas no queda ninguna y la app sigue respondiendo
  await click("Configuración", "nav"); await click("Apariencia", "main"); await click("Desactivadas", "main"); await click("Mesas", "nav");
  assert.equal(await js("document.getAnimations().length"), 0);
  await click("Configuración", "nav"); await click("Apariencia", "main"); await click("Activadas", "main");

  // Una tarifa rara se ajusta sola y un precio raro no se guarda
  await click("Tarifas", "nav"); await type(".list--rates > :nth-child(4) input", 9033); await js("document.activeElement.blur()"); await sleep(60);
  assert.equal((await db()).tables[3].hourly_rate, 9050);
  await click("Inventario", "nav"); await click("Editar", ".list--products > :nth-child(3)"); await type("dialog input[type=number]", 1823); await click("Guardar", "dialog");
  assert.equal((await db()).products[1].price, 1200); await type("dialog input[type=number]", 1850); await click("Guardar", "dialog");
  s = await db(); assert.equal(s.products[1].price, 1850); assert.ok(s.sales.every((v) => v.total % 50 === 0));

  // Cerrar turno
  await click("Mesas", "nav"); await click("Cobrar", ".tcard:nth-child(1)"); await js(`document.querySelector("dialog .btn-big").click()`); await sleep(1300);
  const lines = (await js(`document.querySelector("dialog pre").textContent`)).split("\n");
  assert.ok(lines.some((l) => l.includes("$4.800 -20%")) && lines.every((l) => l.length <= 32), lines.join("\n")); await noPrint();
  s = await db(); assert.equal(s.sales.at(-1).total, fair); const expected = 50000 + s.sales.reduce((a, x) => a + x.total, 0);
  await click("Caja", "nav"); await click("Cerrar caja"); await type("dialog input", expected - 500); await shot("11-cerrar-caja");
  assert.equal(pesos(await text("dialog .bill:last-of-type dd")), -500);
  await click("Siguiente", "dialog"); await click("Cerrar caja", "dialog"); await noPrint(); await shot("12-turnos");
  s = await db(); assert.equal(s.currentCashRegisterId, null); assert.equal(s.cashRegisters[0].final_cash, expected - 500);

  // El empleado no ve Configuración ni puede cambiar tarifas
  await click("Cerrar sesión"); await click("empleado1"); await click("Entrar");
  assert.equal(await text(".notice"), undefined);
  assert.equal(await js(`[...document.querySelectorAll("nav button")].some((b) => b.innerText.includes("Config"))`), false);

  // El empleado abre caja contando a ciegas: sin cifra del sistema y sin poder saltarse nada
  await click("Caja", "nav"); await type("form input", 40000); await click("Siguiente"); await shot("15-conteo-a-ciegas");
  assert.ok(!(await text(".list--count")).includes("sistema"));
  await click("Abrir caja", "form"); assert.equal((await db()).currentCashRegisterId, null);
  s = await db(); for (let i = 0; i < s.products.length; i++) await type(`.list--count > :nth-child(${i + 1}) input`, s.products[i].stock - (i === 0 ? 3 : 0));
  await click("Abrir caja", "form"); await noPrint();
  let l = await lastLog("count_diff"); assert.ok(l.review && l.description.includes("Producto antiguo faltan 3 (sistema 48, contado 45)"), l.description);

  // Ajusta el stock: sin motivo no se puede, y queda con nombre, cantidades y por revisar
  await click("Inventario", "nav"); await assert.rejects(click("Editar", ".list--products"), /no existe/);
  await click("Ajustar", ".list--products > :nth-child(2)"); await click("Quitar", "dialog"); await type("dialog input[type=number]", 99); await pick("dialog select", "Consumo del personal");
  await assert.rejects(click("Guardar ajuste", "dialog"), /deshabilitado/);
  await type("dialog input[type=number]", 3); await pick("dialog select", "Otro motivo"); await sleep(60); await assert.rejects(click("Guardar ajuste", "dialog"), /deshabilitado/);
  await type("dialog input[type=text]", "Se las llevó un proveedor"); await shot("16-ajustar-stock"); await click("Guardar ajuste", "dialog");
  l = await lastLog("stock_adjust"); assert.equal((await db()).products[0].stock, 45); assert.equal(l.user_name, "Camila Rojas"); assert.ok(l.review);
  assert.equal(l.description, "Producto antiguo: quitó 3 (48 → 45). Motivo: Otro motivo. Se las llevó un proveedor");

  // Pausa larga: el tiempo detenido queda escrito y marcado al cobrar
  await click("Mesas", "nav"); await click("Iniciar", ".tcard:nth-child(1)"); await noPrint(); await click("Pausar", ".tcard:nth-child(1)");
  s = await db(); s.sessions.at(-1).paused_at = new Date(Date.now() - 25 * 60e3).toISOString(); await put(s);
  await cdp("Page.navigate", { url: page }); await sleep(500); await click("Continuar"); await login("empleado1");
  await click("Reanudar", ".tcard:nth-child(1)"); assert.match((await lastLog("resume_table")).description, /estuvo 00:25:0\d en pausa/);
  await click("Cobrar", ".tcard:nth-child(1)"); await js(`document.querySelector("dialog .btn-big").click()`); await noPrint();
  l = await lastLog("pay_table"); assert.ok(l.review && /y 00:25:0\d en pausa/.test(l.description), l.description);
  await click("Historial", "nav"); assert.ok(!(await text("main")).includes("Marcar todo")); await click("Cerrar sesión");

  // El administrador lo encuentra todo marcado; revisar no borra nada
  await login("admin"); const waiting = Number(await js(`document.querySelector("nav [data-count]").dataset.count`)); assert.equal(waiting, 3); // conteo, ajuste y pausa
  await click("Historial", "nav"); await shot("17-por-revisar"); assert.equal(await js(`document.querySelectorAll(".list--logs > *").length`), waiting);
  assert.deepEqual((await audit()), []); await size(390, 844); assert.deepEqual((await audit()), []); await shot("18-por-revisar-movil"); await size(1440, 900);
  const before = (await db()).logs.length; await click("Marcar todo como revisado", "main"); s = await db();
  assert.equal(s.logs.length, before + 1); assert.equal(await js(`document.querySelector("nav [data-count]")`), null);
  await pick("main select[aria-label='Filtrar por persona']", s.users[1].id); await sleep(60);
  assert.ok(await js(`[...document.querySelectorAll(".list--logs > * > :last-child")].every((e) => e.innerText === "Camila Rojas")`));
  // Al cambiar la clave de fábrica desaparece el aviso, y la clave no se escribe en el historial
  await click("Cambiarla"); await click("Editar", ".list--users > :nth-child(2)"); await type("dialog input[type=password]", "clave-nueva"); await click("Guardar", "dialog");
  assert.equal(await text(".notice"), undefined); assert.ok(!JSON.stringify((await db()).logs).includes("clave-nueva"));

  // Copia: se guarda, los datos cambian y al restaurar vuelve todo exacto, sin restos de lo posterior
  await click("Datos", "main"); await click("Guardar copia", "main"); const saved = await db();
  const copyFile = join(profile, "datos", readdirSync(join(profile, "datos")).find((n) => n.startsWith("7oriente-copia")));
  await click("Avisos", "nav"); await type("main input", "Posterior a la copia"); await click("Publicar");
  await click("Configuración", "nav"); await click("Datos", "main"); writeFileSync(join(profile, "mala.json"), '{"state":{"users":[]}}');
  await setFile(join(profile, "mala.json")); assert.equal((await db()).notifications.length, saved.notifications.length + 1);
  await setFile(copyFile); s = await db();
  assert.equal(s.logs.at(-1).action, "backup_restore"); assert.deepEqual(s.logs.slice(0, -1), saved.logs); assert.equal(s.currentUserId, null);
  for (const k of ["sales", "sessions", "cashRegisters", "products", "tables", "users", "notifications"]) assert.deepEqual(s[k], saved[k], k);

  // Un año de historial (90.000 movimientos): abre y responde
  const year = Array.from({ length: 90000 }, (_, i) => ({ id: "y" + i, action: "pause_table", description: "Mesa pausada: Mesa 1, con 00:34:10 de juego", user_id: "x", user_name: "Camila Rojas", review: false, metadata: {}, created_at: new Date(1.7e12 + i * 350e3).toISOString() }));
  s = await db(); s.logs = year.concat(s.logs); await put(s); await stop();
  let t0 = Date.now(); await start(); while (!(await js(`!!document.querySelector(".splash")`).catch(() => false))) await sleep(20); const opened = Date.now() - t0;
  await click("Continuar"); await login("admin", "clave-nueva"); await click("Historial", "nav"); await sleep(300);
  // Peor caso: publicar un aviso guarda y vuelve a dibujar; se mide hasta que aparece en pantalla
  await click("Avisos", "nav"); await type("main input", "Medición");
  const tap = await js(`new Promise((ok) => { const n = document.querySelectorAll(".list--notes > *").length, t = performance.now(); document.querySelector("main form .btn").click(); (function f() { document.querySelectorAll(".list--notes > *").length > n ? requestAnimationFrame(() => ok(performance.now() - t)) : requestAnimationFrame(f); })(); })`);
  console.log(`Con 90.000 movimientos: abre en ${opened} ms y guarda y responde en ${Math.round(tap)} ms`);
  assert.ok(opened < 5000 && tap < 300);

  // Trampas desde fuera de la pantalla: el programa las rechaza
  s = await db(); s.logs = s.logs.slice(-300); await put(s); await load("clave-nueva"); await click("Cerrar sesión");
  assert.match((await act("payTable", s.tables[0].id, Date.now())).error, /Vuelve a entrar/);
  await login("empleado1"); const p0 = s.products[0].id;
  for (const [name, ...args] of [["updateProduct", p0, { stock: 1 }], ["markReviewed"], ["updateUser", s.users[1].id, { role: "admin" }], ["setClientMode", "MONITOR"]]) assert.match((await act(name, ...args)).error, /administrador/, name);
  assert.match((await act("updateTable", s.tables[0].id, { hourly_rate: 50 })).error, /tarifa/);
  assert.match((await act("adjustStock", p0, -1, " ")).error, /motivo/);
  assert.match((await act("sellToTable", s.tables[0].id, [{ productId: p0, quantity: -5 }])).error, /cantidad/);
  for (const path of ["copia", "restaurar"]) assert.match((await api(path)).error, /administrador/);
  assert.deepEqual((await db()).products, s.products);

  // En disco no se lee nada, ni con los datos copiados
  await stop(); const raw = readFileSync(join(profile, "datos/7oriente.db"));
  for (const word of ["Camila", "Mesa", "pay_table", "pbkdf2", "clave-nueva"]) assert.equal(raw.includes(word), false, word);

  // Borrar un registro por fuera se nota al abrir
  const cheat = new DatabaseSync(join(profile, "datos/7oriente.db")); cheat.exec("DELETE FROM registros WHERE orden = (SELECT max(orden) FROM registros WHERE lista = 'logs')"); cheat.close();
  await start(); s = await db(); assert.ok(s.logs.at(-1).review && /Faltan 1 registros/.test(s.logs.at(-1).description), s.logs.at(-1).description); await stop();

  // Carpeta llevada a otro PC: Windows no abre la llave (aquí se daña a propósito) y la abre la clave del administrador
  const moved = profile + "-otro-pc"; renameSync(profile, moved); profile = moved;
  const other = new DatabaseSync(join(profile, "datos/7oriente.db")); other.exec("UPDATE llaves SET valor = x'00' WHERE nombre = 'equipo'"); other.close();
  await start(); await click("Continuar"); await type("input[type=password]", "1234"); await click("Abrir los datos"); await shot("19-otro-equipo");
  assert.match(await text(".error"), /no es la clave/); await type("input[type=password]", "clave-nueva"); await click("Abrir los datos"); await login("admin", "clave-nueva");
  assert.equal((await db()).cashRegisters.length, 2); await stop(); await start(); await click("Continuar"); await login("admin", "clave-nueva"); // y ya no la vuelve a pedir

  assert.deepEqual(errors, []); assert.deepEqual(network, []);
  console.log("OK: turno completo, contraste, tamaños, impresión y uso sin internet.");
} catch (e) {
  await shot("fallo"); console.error(e.stack, "\nErrores de consola:", errors, "\nRed:", network); process.exitCode = 1;
} finally {
  await stop();
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
