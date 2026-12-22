// Turnos al azar, repetibles, ejecutados con la lógica original. Escribe entradas.jsonl.
import { writeFileSync } from "node:fs";
import { dispatch } from "./logica.js";
import { nucleo } from "./nucleo.js";
let seed = Number(process.env.RUST_ANYTHING_SEED || 7);
const rnd = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648), int = (n) => Math.floor(rnd() * n), one = (l) => l[int(l.length)];
const out = [], seen = {};
const N = Number(process.env.RUST_ANYTHING_CASES || 1500);
while (out.length < N) {
  // Cerca de cambios de horario, medianoche, fin de semana y cambios de hora de Chile
  let now = new Date(one(["2026-12-18T11:40", "2026-12-18T19:30", "2026-12-18T23:20", "2026-12-21T16:10", "2026-04-04T22:30", "2026-09-05T22:30", "2027-01-01T00:05"])).getTime() + int(3600e3);
  let s = nucleo(now, 1000).seedState();
  if (rnd() < 0.3) s.appSettings.rate_mode = one(["split", "current"]);
  if (rnd() < 0.3) s.appSettings.ticket_width = "58mm";
  if (rnd() < 0.4) s.schedules.push({ id: "noche", scope: "global", table_id: null, days_of_week: [0, 4, 5, 6], start_time: "22:00", end_time: "02:00", kind: "surcharge", percent: 15, active: true });
  if (rnd() < 0.3) s.schedules.push({ id: "mesa", scope: "table", table_id: s.tables[0].id, days_of_week: [0, 1, 2, 3, 4, 5, 6], start_time: "00:00", end_time: "23:59", kind: "discount", percent: 33, active: rnd() < 0.8 });
  s.tables[2].hourly_rate = 6350; s.products[0].name = "Ñandú “premium” 🍺 de nombre larguísimo que no cabe en la boleta";
  for (let k = 0; k < 40; k++) {
    now += one([137, 1000, 61e3, 9 * 60e3, 47 * 60e3, 2.6 * 3600e3]) + int(977);
    const actor = one(s.users).id, t = one(s.tables), used = s.tables.filter((x) => x.status !== "free"), u = used.length ? one(used) : t, p = one(s.products), open = !!s.currentCashRegisterId;
    const cart = () => { const c = [{ productId: p.id, quantity: 1 + int(3) }]; if (rnd() < 0.4) c.push({ productId: one(s.products).id, quantity: rnd() < 0.1 ? 999 : 1 }); return c.filter((v, i) => c.findIndex((w) => w.productId === v.productId) === i); };
    const count = () => s.products.map((q) => ({ product_id: q.id, name: q.name, counted_stock: Math.max(0, q.stock - (rnd() < 0.2 ? int(5) - 1 : 0)) }));
    const table = () => ({ name: one(["Mesa nueva", t.name, "Mesa Ñ"]), color: "#123456", ball_icon: String(1 + int(9)), hourly_rate: 5000 + 50 * int(90) });
    const product = () => ({ name: one([p.name, "Pisco"]), category: one([p.category, "Otros"]), price: 50 * int(90), stock: int(60), low_stock_threshold: one([p.low_stock_threshold, 3]) });
    const choices = [
      ["startTable", [t.status === "free" ? t.id : s.tables[0].id, actor], 6, s.tables.some((x) => x.status === "free") && t.status === "free"], ["pauseTable", [u.id, actor], 5], ["resumeTable", [u.id, actor], 5],
      ["sellToTable", [u.id, cart(), actor], 5], ["migrateTable", [u.id, t.id, actor], 4], ["payTable", [u.id, actor, now - int(20e3)], 4], ["directSale", [cart(), actor], 3],
      ["openCashRegister", [{ initialCash: 10 * int(9000), inventorySnapshot: count() }, actor], 40, !open], ["closeCashRegister", [{ finalCash: 10 * int(20000), inventorySnapshot: count() }, actor], 2, open],
      ["adjustStock", [p.id, int(30) - 18, one(["Llegó mercadería", "Se rompió o venció", ""]), actor], 3], ["updateProduct", [p.id, product(), actor], 1], ["addProduct", [product(), actor], 1], ["deleteProduct", [p.id, actor], 1, s.products.length > 3],
      ["updateTable", [t.id, one([table(), { hourly_rate: 5000 + 50 * int(90) }, { name: t.name }]), actor], 1], ["addTable", [table(), actor], 1, s.tables.length < 7], ["deleteTable", [t.id, actor], 1, t.status === "free" && s.tables.length > 3],
      ["addSchedule", [{ table_id: one([null, t.id]), days_of_week: [int(7)], start_time: "12:00", end_time: "15:30", kind: one(["surcharge", "discount"]), percent: 1 + int(50) }, actor], 1], ["deleteSchedule", [one(s.schedules)?.id, actor], 1, s.schedules.length > 1],
      ["addReservation", [{ table_id: t.id, customer_name: "Íñigo", reservation_date: "2026-12-24", start_time: "20:00", end_time: "22:00", notes: one(["", "8 personas"]) }, actor], 1], ["deleteReservation", [one(s.reservations)?.id, actor], 1, s.reservations.length > 0],
      ["addNotification", ["Aviso ✓", actor], 1], ["login", [one(["admin", "empleado1", "nadie"]), one(["1234", "mala"])], 2], ["logout", [], 1, !!s.currentUserId], ["markReviewed", [actor], 1],
      ["setRateMode", [one(["split", "current"]), actor], 1], ["updatePrintSetting", [one(Object.keys(s.printSettings)), one(["ask", "auto", "off"]), actor], 1], ["updateAppSettings", [one([{ theme: "light" }, { primary_color: "#112233" }, { ticket_width: "58mm", otra: 1 }]), actor], 2], ["setClientMode", [one(["LOCAL", "MONITOR"])], 1],
      ["addUser", [{ username: "ana" + k, password: one(["x", ""]), full_name: "Ana Pérez", role: one(["empleado", "admin"]) }, actor], 1, s.users.length < 5], ["updateUser", [one(s.users).id, { full_name: "Ana P.", active: rnd() < 0.7, ...(rnd() < 0.3 ? { password: "y" } : {}) }, actor], 1], ["deleteUser", [s.users.at(-1).id, s.users[0].id], 1, s.users.length > 2],
    ].filter((c) => c[3] !== false);
    let r = rnd() * choices.reduce((a, c) => a + c[2], 0), c = choices.find((q) => (r -= q[2]) < 0) || choices[0];
    out.push({ fn: "dispatch", args: [s, c[0], c[1], now] });
    if (rnd() < 0.3) out.push({ fn: "bill", args: [s, u, now] });
    const res = dispatch(structuredClone(s), c[0], c[1], now); seen[c[0] + (res.error ? " (error)" : "")] = (seen[c[0] + (res.error ? " (error)" : "")] || 0) + 1;
    if (res.state) { // ids únicos entre pasos, como en la app
      s = JSON.parse(JSON.stringify(res.state).replace(/"id(\d+)"/g, (m, n) => +n < 1000 ? `"p${out.length}_${n}"` : m));
    }
  }
}
if (process.env.RUST_ANYTHING_CASES) process.stdout.write(out.slice(0, N).map((l) => JSON.stringify(l)).join("\n") + "\n");
else { writeFileSync(new URL("entradas.jsonl", import.meta.url), out.slice(0, N).map((l) => JSON.stringify(l)).join("\n") + "\n"); console.log(out.length, seen); }
