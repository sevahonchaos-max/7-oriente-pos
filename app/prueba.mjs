// Recorre un turno completo en el programa, copiado a una carpeta temporal (no toca tus datos).
// Antes: cargo build --profile prueba --features prueba
// Uso: node prueba.mjs [carpeta-para-capturas]
import { spawn } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, readdirSync, renameSync, writeFileSync, copyFileSync, rmSync, existsSync } from "node:fs";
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
let app, ws, phone, phoneFixed;
// Lo que devuelve la app anterior del salón, en vez de buscarla en este equipo
const hours = (n) => new Date(Date.now() - n * 36e5 - new Date().getTimezoneOffset() * 6e4).toISOString().slice(0, 19);
const old = {carpeta: "C:\\VentasStock_Pool\\VentasStock", caja: [{Estado: 1, FechaEstado: hours(5), FondoCaja: 40000}], ventas: [{Efectivo: 10000, Debito: 2000, Transferencia: 3000, Otro: 0}], movimientos: [{Fecha: hours(3), Ingreso: 0, Retiro: 5000, Comentario: "HIELO", Usuario: "ana"}], mesas: [{Id: 1, EtiquetaBoton: "MESA 1", NombreBoton: "P01", MesaActiva: 1, HoraInicio: hours(2)}, {Id: 2, EtiquetaBoton: "MESA 2", NombreBoton: "P01", MesaActiva: 0, HoraInicio: hours(50)}, {Id: 3, EtiquetaBoton: "MESA 3", NombreBoton: "P02", MesaActiva: 0, HoraInicio: null}, {Id: 4, EtiquetaBoton: "MESA 4", NombreBoton: "P02", MesaActiva: 0, HoraInicio: null}, {Id: 5, EtiquetaBoton: "MESA 5 ÑUÑOA", NombreBoton: "P02", MesaActiva: 0, HoraInicio: null}], productos: [{IdProducto: 3, CodigoBarras: "780123", NombreProducto: "COCA COLA", DescripProducto: "", Stock: 20, Prec_UnitCompra: 500, Prec_UnitVenta: 1500, TipoProducto: 1, FlagRebaja: 1, EsPool: 0, Categoria: "Bebidas", Subcategoria: "Latas"}, {IdProducto: 6, CodigoBarras: "C3", NombreProducto: "PAPAS", DescripProducto: "", Stock: -2, Prec_UnitCompra: 0, Prec_UnitVenta: 1000, TipoProducto: 1, FlagRebaja: 1, EsPool: 0, Categoria: null, Subcategoria: null}, {IdProducto: 4, CodigoBarras: "C1", NombreProducto: "PISCOLA", DescripProducto: "", Stock: 0, Prec_UnitCompra: 0, Prec_UnitVenta: 3500, TipoProducto: 2, FlagRebaja: 1, EsPool: 0, Categoria: "Bebidas", Subcategoria: "Latas"}, {IdProducto: 2, CodigoBarras: "P02", NombreProducto: "POOL CHICA", DescripProducto: "", Stock: 0, Prec_UnitCompra: 0, Prec_UnitVenta: 5000, TipoProducto: 1, FlagRebaja: 0, EsPool: 99, Categoria: "Bebidas", Subcategoria: "Latas"}, {IdProducto: 1, CodigoBarras: "P01", NombreProducto: "POOL GRANDE", DescripProducto: "", Stock: 0, Prec_UnitCompra: 0, Prec_UnitVenta: 7000, TipoProducto: 1, FlagRebaja: 0, EsPool: 99, Categoria: "Bebidas", Subcategoria: "Latas"}], bases: [{IdPadre: 4, IdBase: 3, StockRebaja: 1}], consumos: [{Mesa: 1, IdProducto: 3, CantidadArticulo: 2, PrecioUnitario: 1500, NombreProducto: "COCA COLA"}, {Mesa: 1, IdProducto: 4, CantidadArticulo: 1, PrecioUnitario: 3500, NombreProducto: "PISCOLA"}], clientes: [{IdClientePool: 7, RutCliente: 12345678, Nombre: "PEDRO SOTO", Apodo: "EL ZURDO", Celular: "999", Email: "", Observacion: ""}], deudas: [{IdVenta: 102, FechaVenta: hours(60), TotalVenta: 8500, TotalDescuento: 500, Mesa: 2, IdClientePool: 7}], detalles: [{IdVenta: 102, IdProducto: 1, CantidadArticulo: 60, PrecioUnitario: 7000, PrecioTotal: 7000, DetallePool: "POOL 60 MIN", NombreProducto: "POOL GRANDE", EsPool: 99}, {IdVenta: 102, IdProducto: 3, CantidadArticulo: 1, PrecioUnitario: 1500, PrecioTotal: 1500, DetallePool: "COCA COLA", NombreProducto: "COCA COLA", EsPool: 0}], meseros: [{IdMesero: 1, NombreMesero: "Rosa"}], ajustes: [{TiempoMinimo: 30, HoraIniRecargo: "22:00", HoraFinRecargo: "03:00", PorcentajeRecargo: 1.2}]};
writeFileSync(join(profile, "vieja.json"), JSON.stringify(old));
let seq = 0; const wait = new Map(); const errors = []; const network = [];
async function start() {
  const port = 9300 + Math.floor(Math.random() * 600); phone = phoneFixed ?? port + 1000;
  app = spawn(join(profile, "7oriente.exe"), { env: { ...process.env, PUERTO_7O: port, CELULAR_7O: phone, VIEJA_7O: join(profile, "vieja.json") } });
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
async function login(user, password = "1234") { for (let i = 0; i < 40 && (await js(`!!document.querySelector(".splash")`)); i++) await sleep(50); await type("input[autocomplete=username]", user); await type("input[type=password]", password); await click("Entrar"); await sleep(400); }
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
  s = await db(); for (const k of ["products", "schedules", "reservations", "sales", "sessions", "cashRegisters", "notifications", "tournaments"]) assert.deepEqual(s[k], [], k);
  assert.deepEqual(s.users.map((u) => u.full_name), ["Administrador", "Empleado 1"]); assert.deepEqual(s.tables.map((x) => [x.name, x.hourly_rate]), [1, 2, 3, 4].map((n) => ["Mesa " + n, 6000]));
  await click("Inventario", "nav"); assert.match(await text("main"), /Todavía no hay productos/);
  await click("Caja", "nav"); 
  // Billetes: 3 de 20.000, 1 de 10.000, 1 de 5.000 y 1 de 1.000 son $76.000, y así salen en la boleta
  for (const [i, n] of [[1, 3], [2, 1], [3, 1], [5, 1]]) await type(`.list--bills > :nth-child(${i}) input`, n);
  assert.equal(await js(`document.querySelector(".cash-total").value`), "76000"); await shot("01-billetes");
  await click("Siguiente"); assert.match(await text("main"), /No hay productos que contar/); await click("Abrir caja", "form"); await sleep(200);
  const slip = (await js(`document.querySelector("dialog pre").textContent`)).split("\n");
  assert.ok(slip.some((l) => /^3 x \$20\.000 +\$60\.000$/.test(l)) && slip.some((l) => /^Efectivo inicial +\$76\.000$/.test(l)) && slip.every((l) => l.length <= 35), slip.join("\n"));
  assert.ok(await js(`document.querySelector(".ticket img").naturalWidth`) === 306); assert.ok(!(await js(`!!document.querySelector(".ticket .social")`)), "la caja no lleva redes");
  await click("Imprimir", "#root dialog"); for (let i = 0; i < 40 && !existsSync(join(profile, "datos/boleta.pdf")); i++) await sleep(100);
  assert.ok(existsSync(join(profile, "datos/boleta.pdf")), "no se imprimió"); if (shots) { await sleep(1500); copyFileSync(join(profile, "datos/boleta.pdf"), join(shots, "boleta.pdf")); }
  assert.deepEqual((await db()).cashRegisters[0].initial_cash_detail.map((b) => b.value * b.count), [60000, 10000, 5000, 1000]);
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
  for (let i = 1; i <= 11; i++) {
    assert.match(await text(".tour"), new RegExp("^" + i + " de 11"));
    visited.push((await text("nav [aria-current]")).trim() + ((await text("main h1")) === "Configuración" ? "/" + (await text("main .seg [aria-pressed=true]")) : ""));
    for (const [w, hgt] of [[390, 844], [1024, 768], [1440, 900]]) {
      await size(w, hgt); await sleep(400); assert.deepEqual(await audit(), [], `tutorial ${i} a ${w}`);
      assert.ok(await js(`(() => { const r = document.querySelector(".tour").getBoundingClientRect(); return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; })()`), `tutorial ${i} fuera de pantalla a ${w}`);
      if (i === 6) await shot("tutorial-" + w);
    }
    if (i === 3) { await click("Atrás", ".tour"); await click("Siguiente", ".tour"); }
    await click(i === 11 ? "Terminar" : "Siguiente", ".tour");
  }
  assert.deepEqual(visited, ["Configuración/Usuarios", "Inventario", "Tarifas", "Configuración/Impresión", "Caja", "Mesas", "Venta directa", "Torneos", "Historial", "Caja", "Configuración/Datos"]);
  assert.equal(await text(".tour"), undefined); assert.deepEqual(await db(), untouched);
  await click("Tutorial", "main"); await click("Empezar tutorial", "main"); await click("Salir", ".tour"); assert.equal(await text(".tour"), undefined);

  // Datos para el resto de la prueba
  s = await db(); s.currentCashRegisterId = null; s.cashRegisters = []; s.logs = []; s.users[1].full_name = "Camila Rojas"; s.tables[2].hourly_rate = 7000; s.tables[3].hourly_rate = 9000;
  s.products = [["Cerveza", 2200, 48, 15], ["Agua mineral 500cc", 1200, 30, 10], ["Bebida cola 350cc", 1500, 12, 15], ["Papas fritas", 2500, 20, 10], ["Maní salado", 1800, 9, 15]].map(([name, price, stock, low], i) => ({ id: "p" + i, name, category: i < 3 ? "Bebidas" : "Snacks", price, stock, low_stock_threshold: low }));

  // Traspaso: una copia hecha con la versión web, con sus claves sin proteger y el violeta de fábrica
  s.users.forEach((u) => { u.password = "1234"; delete u.factory; }); delete s.tournaments; // esa versión no tenía torneos
  s.appSettings.primary_color = "#7C6FEF"; s.schedules = []; s.products[0].name = "Producto antiguo";
  const setFile = async (path) => { const { root } = await cdp("DOM.getDocument"); const { nodeId } = await cdp("DOM.querySelector", { nodeId: root.nodeId, selector: "input[type=file]" }); await cdp("DOM.setFileInputFiles", { nodeId, files: [path] }); await sleep(1500); };
  const oldCopy = join(profile, "web.json"); writeFileSync(oldCopy, JSON.stringify({ version: "2026", state: s }));
  await click("Configuración", "nav"); await click("Datos", "main"); await setFile(oldCopy); await login("admin");
  assert.ok((await db()).users.every((u) => u.password.startsWith("pbkdf2$") && u.factory));
  assert.equal((await db()).products[0].name, "Producto antiguo");
  assert.equal(await js(`document.documentElement.style.getPropertyValue("--primary")`), "#1F7A54");

  // Abrir caja
  // Borrar y escribir no arrastra un cero: ni 01 ni 10
  await click("Abrir caja"); const typed = () => js(`document.querySelector("form input").value`);
  await type("form input", 7); await cdp("Input.dispatchKeyEvent", { type: "keyDown", key: "Backspace", code: "Backspace", windowsVirtualKeyCode: 8 }); await sleep(40); assert.equal(await typed(), "");
  await cdp("Input.insertText", { text: "1" }); await sleep(40); assert.equal(await typed(), "1"); await type("form input", "0050"); assert.equal(await typed(), "50");
  await type("form .cash-total", 50000); await shot("02-abrir-caja");
  await click("Siguiente"); await click("Abrir caja", "form"); await shot("03-boleta"); await noPrint();
  s = await db();
  assert.equal(s.cashRegisters[0].initial_cash, 50000);
  assert.equal(s.cashRegisters[0].initial_inventory_snapshot[0].name, "Producto antiguo");

  // Iniciar mesa y simular una hora de juego
  // Cada saque de la lista mete las cinco bolas, y la blanca y la de la mesa vuelven a su sitio
  const html = readFileSync(join(here, "interfaz.html"), "utf8"), pool = new Function(html.slice(html.indexOf("  var RACK = "), html.indexOf("  // Pasa un recorrido")) + "; return { RACK, BREAKS, BREAK_FORCE, BREAK_BURST, ball, shoot };")();
  for (const aim of pool.BREAKS) {
    const balls = [pool.ball(172, 50, 7, true), pool.ball(28, 50, 9, true), ...pool.RACK.map((b) => pool.ball(b[1], b[2], 7))]; pool.shoot(balls, -pool.BREAK_FORCE, pool.BREAK_FORCE * aim, 1104, pool.BREAK_BURST);
    assert.ok(balls.slice(2).every((b) => b.pot), `saque ${aim}: quedó una bola`);
    for (const b of balls.slice(0, 2)) assert.ok(Math.hypot(b.path.at(-1)[0] - b.home.x, b.path.at(-1)[1] - b.home.y) < 0.5, `saque ${aim}: no vuelve`);
  }
  await click("Mesas", "nav"); await click("Iniciar", ".tcard:nth-child(1)");
  assert.equal(await js(`[...document.querySelectorAll(".tcard:nth-child(1) .pool-rack")].filter((b) => b.getAnimations().length).length`), 5);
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
  await click("Cobrar", ".tcard:nth-child(2)"); await js(`document.querySelector("dialog .btn-big").click()`); await sleep(80);
  assert.match(await js(`document.querySelector(".tcard:nth-child(2) .pool-ball").getAnimations().map((a) => a.effect.getKeyframes()).find((k) => k.length > 9).at(-1).transform`), /^translate\(100(\.00)?px, 91?(\.00)?px\)/); // al cobrar, la bola de la mesa entra
  await noPrint();

  // Venta directa: el carrito se vacía, un segundo toque no repite la venta
  await click("Venta directa", "nav"); await click("Agregar Papas fritas"); await shot("09-venta-directa");
  await click("Cobrar", ".sell"); await noPrint();
  await assert.rejects(click("Cobrar", ".sell"), /deshabilitado/);
  s = await db(); assert.equal(s.sales.length, 3); assert.equal(s.sales[2].total, 2500);

  // Reserva y aviso
  await click("Reservas", "nav"); await click("Nueva reserva"); await type("dialog input", "Pedro Soto"); await shot("10-reserva"); await click("Guardar reserva", "dialog");
  s = await db(); assert.equal(s.reservations[0].reservation_date, await js(`new Date().toLocaleDateString("sv-SE")`));
  await click("Avisos", "nav"); await type("main input", "Mañana llega la tiza"); await click("Publicar");

  // Torneo de cinco a doble eliminación: se crea, se juega desde Torneos y desde Mesas, y queda en el historial
  await click("Torneos", "nav"); await click("Nuevo torneo"); await type("dialog input", "Copa"); await click("Doble eliminación", "dialog");
  await type("dialog textarea", "Ana\nBeto\nCarla\nDiego\nana"); await click("Crear torneo", "dialog"); assert.equal((await db()).tournaments.length, 0); // repetida
  await type("dialog textarea", "Ana\nBeto\nCarla\nDiego\nElisa"); await shot("20-torneo-nuevo"); await click("Crear torneo", "dialog"); await sleep(1500); await shot("21-torneo-cuadro");
  const cup = async () => (await db()).tournaments.at(-1), ready = (c) => c.matches.findIndex((m) => !m.score && m.players.every((p) => p !== null && p >= 0));
  const openMatch = async (i) => { await js(`(() => { const b = document.querySelector('main .bracket:not(.bracket--mini) [data-m="${i}"]'); b.scrollIntoView({ block: "center", inline: "center" }); b.click(); })()`); await sleep(120); };
  let c = await cup(), i = ready(c); await openMatch(i); assert.equal(await js(`document.querySelector("dialog .btn-primary").disabled`), true); // sin empates
  await pick("dialog select", c.matches[i].table ?? (await db()).tables[1].id); await sleep(80); await shot("22-torneo-partido");
  await click("Cerrar", "dialog"); await sleep(300); assert.equal(await text(".match.is-live .match-table"), (await db()).tables[1].name);
  // Desde Mesas: la versión mini muestra el partido en juego, y anotar ahí hace rodar las bolas
  await click("Mesas", "nav"); assert.match(await text(".cup-mini .chip.is-live"), /Mesa 2/); await shot("23-torneo-mini");
  await js(`document.querySelector(".cup-mini .chip.is-live").click()`); await sleep(120); await type("dialog .match-score:nth-child(1) input", 5); await type("dialog .match-score:nth-child(2) input", 3); await click("Guardar resultado", "dialog");
  assert.equal(await js(`document.querySelectorAll(".cup-mini .runner").length`), 2, "ganador y perdedor ruedan"); await sleep(2200); assert.equal(await js(`document.querySelectorAll(".runner").length`), 0);
  assert.deepEqual((await cup()).matches[i].score, [5, 3]);
  await click("Ocultar", ".cup-mini"); assert.equal(await js(`!!document.querySelector(".cup-mini .bracket")`), false); await click("Mostrar", ".cup-mini");
  await click("Ver torneo", ".cup-mini"); await sleep(900);
  for (let first = true; (i = ready(c = await cup())) !== -1; first = false) {
    await openMatch(i); await type("dialog .match-score:nth-child(1) input", 2); await type("dialog .match-score:nth-child(2) input", 4); await click("Guardar resultado", "dialog"); await sleep(first ? 700 : 150); if (first) await shot("24-torneo-rodando");
  }
  // Un resultado que ya definió otro partido no se borra; el último sí
  await openMatch(0 + c.matches.findIndex((m) => m.score)); await click("Borrar resultado", "dialog"); assert.ok(JSON.stringify((await cup()).matches) === JSON.stringify(c.matches)); await click("Cerrar", "dialog");
  await sleep(2600); await shot("25-campeon"); const winner = c.players[c.podium[0]]; assert.match(await text(".champion"), new RegExp("Campeón\\s+" + winner)); assert.equal(c.podium.length, 3);
  await size(390, 844); await sleep(200); assert.deepEqual(await audit(), []); await size(1440, 900);
  await click("Terminar torneo"); c = await cup(); assert.ok(c.status === "closed" && c.closed_at); await click("Volver a torneos"); assert.match(await text(".list--cups"), new RegExp("Copa[^]*" + winner)); await shot("26-torneos-historial");
  assert.equal((await act("scoreMatch", c.id, 0, 1, 0)).error, "Ese torneo ya terminó"); await click("Mesas", "nav"); assert.equal(await js(`!!document.querySelector(".cup-mini")`), false);
  // Todos contra todos: queda en juego para revisar la mini y la tabla en todos los tamaños
  await act("createTournament", { name: "Liga de los jueves", format: "round", players: ["Ana", "Beto", "Carla", "Diego"] }); c = await cup(); await load("1234");
  await click("Torneos", "nav"); await click("Ver Liga de los jueves"); await openMatch(0); await type("dialog .match-score:nth-child(1) input", 1); await type("dialog .match-score:nth-child(2) input", 5); await click("Guardar resultado", "dialog"); await sleep(900);
  assert.equal(await text(".list--standings > :nth-child(2) .match-name"), c.players[c.matches[0].players[1]]);
  for (const w of [1440, 390]) { await size(w, 900); await sleep(200); assert.deepEqual(await audit(), [], `liga a ${w}`); await shot("27-liga-" + w); } await size(1440, 900); await click("Volver a torneos");

  // Contraste, desbordes y tamaño táctil en todas las vistas, temas y anchos
  await click("Mesas", "nav"); await click("Iniciar", ".tcard:nth-child(1)"); await noPrint();
  const views = ["Mesas", "Caja", "Venta directa", "Inventario", "Torneos", "Reservas", "Tarifas", "Avisos", "Historial", "Configuración"];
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
  // Barra lateral blanca: solo se ofrece en el modo claro, y ahí también se lee todo
  await size(1440, 900); await click("Configuración", "nav"); await click("Apariencia", "main"); await click("Blanca", "main"); await sleep(400);
  assert.equal(await js(`getComputedStyle(document.querySelector(".side")).backgroundColor`), "rgb(255, 255, 255)"); problems.push(...(await audit()).map((p) => "barra blanca: " + p)); await shot("28-barra-blanca");
  await click("Oscuro", "main"); await sleep(400); assert.notEqual(await js(`getComputedStyle(document.querySelector(".side")).backgroundColor`), "rgb(255, 255, 255)"); await assert.rejects(click("Blanca", "main"), /no existe/); await click("Claro", "main");
  assert.deepEqual(problems, []);
  await size(1440, 900);

  // La prueba de impresión sale por Windows, en 80 y 58 mm
  await click("Configuración", "nav"); await click("Impresión", "main"); await click("Por Windows", "main");
  for (const w of ["80 mm", "58 mm"]) {
    // Windows retiene el PDF anterior un momento
    for (let i = 0; ; i++) { try { rmSync(join(profile, "datos/boleta.pdf"), { force: true }); break; } catch (e) { if (i > 50) throw e; await sleep(200); } }
    await click(w, "main"); await click("Imprimir prueba");
    for (let i = 0; i < 40 && !existsSync(join(profile, "datos/boleta.pdf")); i++) await sleep(100);
    assert.ok(existsSync(join(profile, "datos/boleta.pdf")), `${w}: no se imprimió`);
  }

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

  // Animación de inicio: nítida, se repite desde Apariencia, no tapa la app al terminar y se puede apagar
  const splash = () => js(`!!document.querySelector(".splash")`), introSeg = (label) => js(`[...document.querySelectorAll("main [role=group], main fieldset")].filter((e) => /Animación de inicio/.test(e.innerText + e.ariaLabel)).at(-1).querySelectorAll("button")[${label}].click()`);
  const reopen = async () => { await cdp("Page.navigate", { url: page }); await sleep(700); };
  await reopen(); assert.equal(await splash(), true);
  assert.ok(await js(`document.querySelector(".splash-scene").width >= Math.floor(Math.min(2560, innerWidth * devicePixelRatio))`), "la escena se dibuja con menos píxeles que la pantalla");
  assert.equal(await js(`document.querySelectorAll(".splash-logo svg").length`), 11);
  await click("Continuar"); await login("admin"); await sleep(300); assert.equal(await splash(), false);
  await click("Configuración", "nav"); await click("Apariencia", "main"); await click("Ver ahora", "main"); await sleep(300); assert.equal(await splash(), true);
  await sleep(6500); assert.equal(await splash(), false); assert.equal(await text("main h1"), "Configuración");
  await introSeg(1); await sleep(200); assert.equal((await db()).appSettings.intro, "off"); await reopen(); assert.equal(await splash(), false);
  await login("admin"); await click("Configuración", "nav"); await click("Apariencia", "main"); await introSeg(0); await sleep(200); assert.equal((await db()).appSettings.intro, "on");

  // Con las animaciones apagadas no queda ninguna y la app sigue respondiendo
  await click("Configuración", "nav"); await click("Apariencia", "main"); await click("Desactivadas", "main"); await click("Mesas", "nav");
  assert.equal(await js("document.getAnimations().length"), 0); assert.ok(await js(`!!document.querySelector(".cup-mini")`));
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
  assert.ok(lines.some((l) => l.includes("$4.800 -20%")) && lines.every((l) => l.length <= 32), lines.join("\n")); assert.equal(await js(`document.querySelector(".ticket .social").naturalWidth`), 352); await js(`document.querySelector(".ticket .social").scrollIntoView()`); await shot("70-boleta-redes"); await noPrint();
  s = await db(); assert.equal(s.sales.at(-1).total, fair); const expected = 50000 + s.sales.reduce((a, x) => a + x.total, 0);
  await click("Caja", "nav"); await click("Cerrar caja");
  for (const [w, hgt] of [[390, 844], [1440, 900]]) { await size(w, hgt); await sleep(400); assert.deepEqual(await audit(), [], `billetes a ${w}`); }
  await type("dialog .cash-total", expected - 500); await shot("11-cerrar-caja");
  assert.equal(pesos(await text("dialog .bill:last-of-type dd")), -500);
  await click("Siguiente", "dialog"); await click("Cerrar caja", "dialog"); await noPrint(); await shot("12-turnos");
  s = await db(); assert.equal(s.currentCashRegisterId, null); assert.equal(s.cashRegisters[0].final_cash, expected - 500);

  // El empleado no ve Configuración ni puede cambiar tarifas
  await click("Cerrar sesión"); await click("empleado1"); await click("Entrar");
  assert.equal(await text(".notice"), undefined);
  assert.equal(await js(`[...document.querySelectorAll("nav button")].some((b) => b.innerText.includes("Config"))`), false);

  // El empleado abre caja contando a ciegas: sin cifra del sistema y sin poder saltarse nada
  await click("Caja", "nav"); await type("form .cash-total", 40000); await click("Siguiente"); await shot("15-conteo-a-ciegas");
  assert.ok(!(await text(".list--count")).includes("sistema"));
  await click("Abrir caja", "form"); assert.equal((await db()).currentCashRegisterId, null);
  s = await db(); for (let i = 0; i < s.products.length; i++) await type(`.list--count > :nth-child(${i + 1}) input`, s.products[i].stock - (i === 0 ? 3 : 0));
  await click("Abrir caja", "form"); await noPrint();
  let l = await lastLog("count_diff"); assert.ok(l.review && l.description.includes("Producto antiguo faltan 3 (sistema 48, contado 45)"), l.description);

  // Modifica el dinero con la caja abierta: sin motivo no se puede, y queda con nombre, antes y después
  {
    await assert.rejects(click("Guardar cambio", "dialog"), /no existe/); await click("Caja", "nav"); await click("Modificar dinero"); await click("Retirar", "dialog");
    await type("dialog input[type=number]", 5000); await assert.rejects(click("Guardar cambio", "dialog"), /deshabilitado/);
    await type("dialog input[type=text]", "Compra de hielo"); await shot("16b-modificar-dinero"); await click("Guardar cambio", "dialog");
    const m = await lastLog("cash_move"); assert.equal(m.user_name, "Camila Rojas"); assert.ok(m.review);
    assert.equal(m.description, "Retiro de efectivo: $5.000. Caja de $40.000 a $35.000. Motivo: Compra de hielo");
    assert.match((await act("addCashMove", "out", 1000000, "x")).error, /No alcanza/); assert.match((await act("addCashMove", "in", 100, " ")).error, /motivo/);
    assert.match(await text("main"), /Efectivo esperado[\s\S]*35\.000/);
  }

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
  await login("admin"); const waiting = Number(await js(`document.querySelector("nav [data-count]").dataset.count`)); assert.equal(waiting, 4); // conteo, dinero, ajuste y pausa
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
  for (const k of ["sales", "sessions", "cashRegisters", "tournaments", "products", "tables", "users", "notifications"]) assert.deepEqual(s[k], saved[k], k);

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

  // Cuentas de clientes, división entre dos y pagos desde máquinas, con clics reales
  {
    s = await db(); s.currentCashRegisterId = null; for (const x of s.cashRegisters) x.status = "closed"; for (const x of s.sessions) x.status = "closed"; for (const x of s.tables) { x.status = "free"; x.current_session_id = null; } s.schedules = []; await put(s);
    await act("openCashRegister", { initialCash: 0, cashDetail: [], inventorySnapshot: (await db()).products.map((p) => ({ product_id: p.id, counted_stock: p.stock })) });
    s = await db(); s.appSettings.print_mode = "off"; for (const k in s.printSettings) s.printSettings[k] = "off"; s.products[0].stock = 50; await put(s); await load("clave-nueva");
    await click("Máquinas", "nav"); await click("Modificar", "main"); await click("Fijar total", "dialog"); await type("dialog input[type=number]", 20000); await click("Guardar cambio", "dialog");
    await click("Pagar", "main"); await type("dialog input[type=number]", 5000); await type("dialog input[placeholder='Cliente nuevo']", "Carla"); await click("Crear", "dialog");
    await assert.rejects(click("Pagar", "dialog"), /deshabilitado/); await type("dialog .modal-body > form > label input[type=text], dialog form input[maxlength='200']", "Premio"); await shot("30-pagar-maquinas"); await click("Pagar", "dialog");
    s = await db(); assert.equal(s.machinesCash, 15000); assert.equal(s.machinePayouts.at(-1).client_name, "Carla");
    await click("☆ Marcar", "main"); assert.ok((await db()).clients.some((c) => c.favorite_machines)); await shot("31-maquinas");
    await click("Venta directa", "nav"); await js(`document.querySelector(".stepper button:last-child").click()`); await click("Dividir entre 2", "main");
    const carla = (await db()).clients.find((c) => c.name === "Carla").id;
    await pick(".sell-foot .stack > .stack:nth-of-type(2) select", carla);
    await pick(".sell-foot .stack > .stack:nth-of-type(3) select", "now:cash"); await sleep(80); await shot("32-dividir"); await click("Cobrar", ".sell-foot");
    s = await db(); const two = s.sales.slice(-2); assert.equal(two[0].status, "open"); assert.equal(two[0].total + two[1].total, s.products[0].price);
    await click("Clientes", "nav"); assert.equal(await js(`[...document.querySelectorAll("nav button[data-count]")].find((b) => b.innerText.includes("Clientes")).dataset.count`), "1");
    await shot("33-deudores"); await click("Ver cuenta", "main"); await shot("34-cuenta");
    rmSync(join(profile, "datos/boleta.pdf"), { force: true }); await click("Imprimir cuenta", "dialog"); for (let i = 0; i < 60 && !existsSync(join(profile, "datos/boleta.pdf")); i++) await sleep(100);
    assert.ok(existsSync(join(profile, "datos/boleta.pdf")), "no se imprimió la cuenta"); await js(`window.confirm = () => true`); await click("Pagar todo", "dialog"); await click("Cerrar", "dialog");
    assert.match(await text("main"), /Nadie debe dinero/); assert.equal((await db()).sales.at(-2).status, "paid");
    await size(390, 844); await click("Máquinas", "nav"); assert.deepEqual(await audit(), []); await shot("35-maquinas-movil"); await size(1440, 900); assert.deepEqual(await audit(), []);
  }
  // Distribución clásica: mismo diseño, menú y botones como en la app anterior
  {
    await click("Configuración", "nav"); await click("Apariencia", "main"); await js(`window.confirm = () => true`); await click("Clásica", "main"); await sleep(200);
    assert.equal(await js(`!!document.querySelector(".menubar") && !document.querySelector(".side, .w-root")`), true);
    await click("Reportes", ".menubar"); await click("Ventas diarias", ".drop"); assert.match(await text("main"), /Total/); await shot("40-clasica-reportes");
    for (const [menu, item] of [["Ventas", "Meseros"], ["Inventario", "Categorías"], ["Configurar mesas", "Tiempo mínimo de juego"]]) { await click(menu, ".menubar"); await click(item, ".drop"); }
    await act("addWaiter", "rosa"); await act("addCategory", "tragos", null); await load("clave-nueva");
    await click("Iniciar", ".tcard:nth-child(1)"); await sleep(1700);
    s = await db(); s.tables.find((x) => x.status !== "free").started_at = new Date(Date.now() - 36e5).toISOString(); await put(s); await load("clave-nueva"); await click("Ir a pagar mesa", ".quickbar"); await click((await js(`document.querySelector("dialog .modal-body button").innerText`)).trim(), "dialog");
    await assert.rejects(click((await js(`document.querySelector("dialog .btn-big").innerText`)).trim(), "dialog"), /deshabilitado/);
    const waiter = (await db()).waiters[0].id; await pick("dialog select:not(.pay-method)", waiter); await pick("dialog .pay-method", "debit"); await click("10%", "dialog"); await shot("41-clasica-cobro");
    await js(`document.querySelector("dialog .btn-big").click()`); await sleep(300);
    s = await db(); const sale = s.sales.at(-1); assert.equal(sale.waiter_id, waiter); assert.equal(sale.payments.debit, sale.total + sale.tip); assert.ok(sale.tip > 0);
    await click("Ventas", ".menubar"); await click("Anular una venta", ".drop"); await js(`window.confirm = () => true`); await click("Anular", "main"); assert.equal((await db()).sales.at(-1).kind, "void");
    await click("Ventas pool", ".quickbar"); await shot("42-clasica-salon"); assert.deepEqual(await audit(), []);
    await click("Caja", ".menubar"); await shot("43-clasica-menu");
    s = await db(); s.appSettings.theme = "light"; await put(s); await load("clave-nueva"); assert.deepEqual(await audit(), []); await shot("44-clasica-claro");
    await size(390, 844); await sleep(150); assert.deepEqual(await audit(), []); await shot("45-clasica-movil"); await size(1440, 900);
    await click((await js(`document.querySelector(".top-user").innerText`)).trim(), ".top"); await click("Cerrar", "dialog");
    await click("Interfaz nueva", ".menubar"); await sleep(200); assert.equal(await js(`!!document.querySelector(".side") && !document.querySelector(".menubar")`), true);
  }
  // Mesas de cartas y dominó, y venta directa desde Mesas
  {
    await load("clave-nueva"); await click("Mesas", "nav"); await click("Nueva mesa", "main"); await click("Cartas", "dialog"); await shot("50-nueva-mesa"); await click("Guardar", "dialog");
    await click("Nueva mesa", "main"); await click("Dominó", "dialog"); await click("Guardar", "dialog");
    s = await db(); assert.deepEqual(s.tables.slice(-2).map((x) => [x.name, x.kind]), [["Cartas", "cartas"], ["Dominó", "domino"]]);
    assert.ok((await act("addTable", { name: "x", kind: "otra", color: "#000000", ball_icon: "1", hourly_rate: 1000 })).error);
    await click("Iniciar", ".tcard:nth-last-child(2)"); await sleep(900); await js(`document.querySelector(".tcard:last-child").scrollIntoView()`); await shot("51-cartas-domino"); assert.deepEqual(await audit(), []);
    await js(`document.querySelector("main").scrollTop = 0`); await click("Venta directa", "main"); assert.match(await text("main h1"), /Venta directa/);
  }
  // Sincronizar con la app anterior: se niega con trabajo abierto, muestra la lista, y solo cambia al confirmar
  {
    assert.match((await api("vieja")).error, /Primero cobra/);
    s = await db(); s.currentCashRegisterId = null; for (const x of s.cashRegisters) x.status = "closed"; for (const x of s.sessions) x.status = "closed"; for (const x of s.tables) Object.assign(x, { status: "free", started_at: null, current_session_id: null }); await put(s); await load("clave-nueva");
    await click("Configuración", "nav"); await click("Datos", "main");
    const before = JSON.stringify(await db()); await click("Sincronizar", "main"); for (let i = 0; i < 80 && !(await text("dialog")); i++) await sleep(100);
    const list = await text("dialog"); for (const w of [/fondo|Caja abierta/, /Efectivo esperado en caja: \$45\.000/, /MESA 1: en juego/, /2 × COCA COLA/, /PEDRO SOTO debe \$8\.000/]) assert.match(list, w);
    await shot("52-sincronizar"); assert.deepEqual(await audit(), []); await click("Cancelar", "dialog"); assert.equal(JSON.stringify(await db()), before);
    await click("Sincronizar", "main"); for (let i = 0; i < 80 && !(await text("dialog")); i++) await sleep(100); await click("Aplicar cambios", "dialog"); for (let i = 0; i < 80 && (await text("dialog")); i++) await sleep(100);
    s = await db(); assert.equal(s.logs.at(-1).action, "old_app_sync"); assert.equal(s.tables.filter((x) => !x.kind).length, 5); assert.equal(s.tables.filter((x) => x.kind).length, 2);
    assert.ok(readdirSync(join(profile, "datos")).some((x) => x.startsWith("7oriente-copia-")));
    await click("Mesas", "nav"); await sleep(200); await shot("53-sincronizada"); assert.match(await text(".tcard:first-child .pool-time"), /^0?2:0/);
    await stop(); await start(); await click("Continuar"); await login("admin", "clave-nueva"); assert.deepEqual((await db()).tables, s.tables); // quedó en disco
    await click("Caja", "nav"); assert.match(await text("main"), /45\.000/); await click("Clientes", "nav"); assert.match(await text("main"), /PEDRO SOTO/); await click("Mesas", "nav");
    await click("Cobrar", ".tcard:first-child"); await pick("dialog select:not(.pay-method)", s.waiters[0].id); await js(`document.querySelector("dialog .btn-big").click()`); await sleep(300); assert.equal((await db()).sales.at(-1).kind, "table");
    assert.match((await api("vieja")).error, /Ya se trabajó/);
    s = await db(); s.appSettings.theme = "light"; s.appSettings.sidebar = "light"; await put(s); await load("clave-nueva"); await shot("54-logo-claro");
    assert.ok(!decodeURIComponent(await js(`document.querySelector(".side-logo").src`)).includes("#FAF6F5"));
  }
  // Mirar desde el celular: solo un administrador con clave propia, solo lectura, y se corta al cambiar la clave
  {
    const post = (path, body) => fetch(`http://127.0.0.1:${phone}/api/${path}`, { method: "POST", body: JSON.stringify(body) }), ask = async (path, body) => (await post(path, body)).json();
    s = await db(); const admin = s.users.find((x) => x.username === "admin"), staff = s.users.find((x) => x.role === "empleado");
    for (const [user, password] of [["admin", "mala"], ["nadie", ""], [staff.username, "1234"]]) assert.match((await ask("entrar", { user, password })).error, /incorrectos/);
    admin.factory = true; await put(s); assert.match((await ask("entrar", { user: "admin", password: "clave-nueva" })).error, /1234/); admin.factory = false;
    const day = (n) => new Date(Date.now() - n * 864e5).toISOString();
    s.sales.push({ ...s.sales.at(-1), id: "vieja-de-un-mes", cash_register_id: "otra", client_id: null, status: undefined, paid_register_id: null, created_at: day(30) }); await put(s);
    for (const path of ["accion", "_leer", "_poner", "copia", "restaurar", "salir", "estado"]) assert.equal((await post(path, { name: "logout", args: [] })).status, 404, path);
    assert.deepEqual([await ask("mirar", {}), await ask("mirar", { token: "x" })], [{ out: true }, { out: true }]);
    const { token } = await ask("entrar", { user: "admin", password: "clave-nueva" }), seen = await ask("mirar", { token });
    assert.ok(!JSON.stringify(seen).includes("pbkdf2$")); assert.ok(!seen.state.sales.some((x) => x.id === "vieja-de-un-mes")); assert.ok(seen.state.sales.length); assert.deepEqual(await ask("mirar", { token, seen: seen.seen }), { same: true });

    const fromPc = (x) => js(`fetch("${page}api/_poner", { method: "POST", mode: "no-cors", body: ${JSON.stringify(JSON.stringify(x))} }).then(() => 1)`);
    await size(390, 844); await cdp("Page.navigate", { url: `http://127.0.0.1:${phone}/` }); await sleep(800); await login("admin", "mala"); await sleep(1200); assert.match(await text(".error"), /incorrectos/);
    await login("admin", "clave-nueva"); await sleep(500); assert.match(await text(".notice"), /Solo lectura/); await shot("60-celular-mesas"); assert.deepEqual(await audit(), []);
    assert.ok(!(await js(`[...document.querySelectorAll("button")].some((b) => /^(Iniciar|Cobrar|Nueva mesa|Venta directa|Terminal)$/.test(b.innerText.trim()))`)));
    const free = s.tables.find((x) => x.status === "free"); free.name = "Recién cambiada"; await fromPc(s); await sleep(5600); assert.match(await text("main"), /Recién cambiada/);
    for (const v of ["Caja", "Clientes", "Máquinas", "Historial"]) { await click(v, "nav"); await sleep(200); await shot("61-celular-" + v); assert.deepEqual(await audit(), [], v); }
    admin.password = s.users.find((x) => x.id === staff.id).password; await fromPc(s); assert.deepEqual(await ask("mirar", { token }), { out: true }); await sleep(5600); assert.ok(await js(`!!document.querySelector(".login")`));
    network.length = 0; await size(1440, 900); await load("1234");
    for (let i = 0; i < 10; i++) assert.match((await ask("entrar", { user: "admin", password: "mala" })).error, /incorrectos/);
    assert.match((await ask("entrar", { user: "admin", password: "1234" })).error, /Demasiados/);
    // El link de verdad necesita internet y baja 56 MB: solo con LINK=1
    if (process.env.LINK) {
      const url = async () => { for (let i = 0; i < 300; i++) { const v = await js(`document.querySelector("input[readonly]")?.value || document.querySelector(".error")?.innerText`); if (v) return v; await sleep(500); } };
      const alive = (u) => fetch(u).then((r) => r.ok, () => false), open = async () => { await click("Configuración", "nav"); await click("Datos", "main"); };
      await open(); await click("Crear link", "main"); await shot("62-creando"); const first = await url(); assert.match(first, /^https:\/\/[a-z0-9-]+\.trycloudflare\.com$/);
      await js(`document.querySelector("input[readonly]").scrollIntoView({ block: "center" })`); await shot("63-link"); assert.deepEqual(await audit(), []); assert.ok(await alive(first));
      assert.equal((await fetch(first + "/api/accion", { method: "POST", body: "{}" })).status, 404); assert.deepEqual(await (await fetch(first + "/api/mirar", { method: "POST", body: "{}" })).json(), { out: true });
      phoneFixed = phone; await stop(); assert.ok(!(await alive(first))); await start(); await click("Continuar"); await login("admin", "1234"); await open(); assert.equal(await url(), first); // el mismo link al reabrir
      const again = await (await fetch(first + "/api/entrar", { method: "POST", body: JSON.stringify({ user: "admin", password: "1234" }) })).json(); assert.ok(again.token); assert.ok((await (await fetch(first + "/api/mirar", { method: "POST", body: JSON.stringify(again) })).json()).state.tables.length);
      await click("Apagar", "main"); await sleep(1500); assert.ok(!(await alive(first))); assert.equal((await db()).logs.at(-1).action, "phone_link"); network.length = 0;
    }
  }
  assert.deepEqual(errors, []); assert.deepEqual(network, []);
  console.log("OK: turno completo, contraste, tamaños, impresión y uso sin internet.");
} catch (e) {
  await shot("fallo"); console.error(e.stack, "\nErrores de consola:", errors, "\nRed:", network); process.exitCode = 1;
} finally {
  await stop();
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
