// Lógica original de 7 Oriente, copiada sin cambios de 7oriente-pos.html. Es la referencia
// contra la que se comprueba el Rust; la app no la usa. Solo el reloj y los ids son fijos.
export function nucleo(clock, count) {
class Date extends globalThis.Date {
  constructor(...a) { a.length ? super(...a) : super(clock); }
  static now() { return clock; }
}
function uid() { return "id" + ++count; }
function nowISO() { return new Date().toISOString(); }

var EVENT_KEYS = {
  OPEN_CASH: "open_cash",
  CLOSE_CASH: "close_cash",
  START_TABLE: "start_table",
  PAY_TABLE: "pay_table",
  DIRECT_SALE: "direct_sale",
  MIGRATE_TABLE: "migrate_table"
};

var EVENT_LABELS = {
  open_cash: "Apertura de caja",
  close_cash: "Cierre de caja",
  start_table: "Inicio de mesa",
  pay_table: "Pago de mesa",
  direct_sale: "Venta directa",
  migrate_table: "Cambio de mesa"
};


var RATE_MODES = {
  split: { label: "Cada tramo a su tarifa", help: "Quien juega de 16:00 a 18:00 con un descuento que termina a las 17:00 paga una hora con descuento y otra normal." },
  current: { label: "Todo a la tarifa del cobro", help: "Quien juega de 16:00 a 18:00 con un descuento que termina a las 17:00 paga las dos horas a la tarifa normal." }
};

var DAYS_LABELS = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];

// 42 columnas caben en toda Epson de 80 mm (TM-T88: 42, TM-T20: 48).
var TICKET_WIDTHS = { "58mm": 32, "80mm": 42 };

var DEFAULT_COLORS = { primary_color: "#1F7A54", accent_color: "#C08A2E", secondary_color: "#4A362B" };


function formatMoney(n) {
  var value = Math.round(Number(n) || 0);
  try {
    return new Intl.NumberFormat("es-CL", {
      style: "currency",
      currency: "CLP",
      maximumFractionDigits: 0
    }).format(value);
  } catch (e) {
    return "$" + value.toString().replace(/\B(?=(\d{3})+(?!\d))/g, ".");
  }
}

function formatDateTime(iso) {
  if (!iso) return "—";
  var d = new Date(iso);
  return d.toLocaleString("es-CL", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit"
  });
}

function formatTime(iso) {
  if (!iso) return "—";
  var d = new Date(iso);
  return d.toLocaleTimeString("es-CL", { hour: "2-digit", minute: "2-digit" });
}

function formatDuration(totalSeconds) {
  var s = Math.max(0, Math.floor(Number(totalSeconds) || 0));
  var hh = Math.floor(s / 3600);
  var mm = Math.floor((s % 3600) / 60);
  var ss = s % 60;
  function pad(n) { return n < 10 ? "0" + n : "" + n; }
  return pad(hh) + ":" + pad(mm) + ":" + pad(ss);
}

function byId(list, id) {
  for (var i = 0; i < list.length; i++) {
    if (list[i].id === id) return list[i];
  }
  return null;
}

function sortByDateDesc(list, field) {
  return list.slice().sort(function (a, b) {
    return new Date(b[field]).getTime() - new Date(a[field]).getTime();
  });
}


function seedState() {
  var adminId = uid();
  var empleadoId = uid();
  var t1 = uid(), t2 = uid(), t3 = uid(), t4 = uid();

  var products = [
    { id: uid(), name: "Cerveza Cristal 350cc", category: "Bebidas", price: 2200, stock: 48, low_stock_threshold: 15 },
    { id: uid(), name: "Agua mineral 500cc", category: "Bebidas", price: 1200, stock: 30, low_stock_threshold: 10 },
    { id: uid(), name: "Bebida cola 350cc", category: "Bebidas", price: 1500, stock: 12, low_stock_threshold: 15 },
    { id: uid(), name: "Papas fritas", category: "Snacks", price: 2500, stock: 20, low_stock_threshold: 10 },
    { id: uid(), name: "Maní salado", category: "Snacks", price: 1800, stock: 9, low_stock_threshold: 15 },
    { id: uid(), name: "Taco de pool (arriendo)", category: "Accesorios", price: 1000, stock: 25, low_stock_threshold: 5 },
    { id: uid(), name: "Tiza pool", category: "Accesorios", price: 500, stock: 40, low_stock_threshold: 10 }
  ];

  var tables = [
    { id: t1, name: "Mesa 1", color: "#1F5C42", ball_icon: "1", hourly_rate: 6000, status: "free", started_at: null, accumulated_seconds: 0, current_session_id: null, current_cash_register_id: null, sort_order: 1 },
    { id: t2, name: "Mesa 2", color: "#2A6FDB", ball_icon: "2", hourly_rate: 6000, status: "free", started_at: null, accumulated_seconds: 0, current_session_id: null, current_cash_register_id: null, sort_order: 2 },
    { id: t3, name: "Mesa 3", color: "#7A2E2E", ball_icon: "7", hourly_rate: 7000, status: "free", started_at: null, accumulated_seconds: 0, current_session_id: null, current_cash_register_id: null, sort_order: 3 },
    { id: t4, name: "Mesa VIP", color: "#C08A2E", ball_icon: "8", hourly_rate: 9000, status: "free", started_at: null, accumulated_seconds: 0, current_session_id: null, current_cash_register_id: null, sort_order: 4 }
  ];

  var printSettings = {};
  Object.keys(EVENT_KEYS).forEach(function (k) {
    printSettings[EVENT_KEYS[k]] = "ask";
  });

  return {
    users: [
      { id: adminId, username: "admin", password: "1234", full_name: "Administrador General", role: "admin", active: true },
      { id: empleadoId, username: "empleado1", password: "1234", full_name: "Camila Rojas", role: "empleado", active: true }
    ],
    currentUserId: null,
    clientMode: "LOCAL",
    notifications: [],
    cashRegisters: [],
    currentCashRegisterId: null,
    tables: tables,
    sessions: [],
    reservations: [],
    schedules: [
      { id: uid(), scope: "global", table_id: null, days_of_week: [5, 6], start_time: "20:00", end_time: "23:59", kind: "surcharge", percent: 20, active: true },
      { id: uid(), scope: "global", table_id: null, days_of_week: [1, 2, 3, 4], start_time: "12:00", end_time: "17:00", kind: "discount", percent: 20, active: true }
    ],
    products: products,
    sales: [],
    printSettings: printSettings,
    logs: [],
    appSettings: {
      theme: "dark",
      primary_color: DEFAULT_COLORS.primary_color,
      accent_color: DEFAULT_COLORS.accent_color,
      secondary_color: DEFAULT_COLORS.secondary_color,
      ticket_width: "80mm",
      printer_method: "direct",
      printer_baud: 9600,
      printer_cut: true,
      printer_drawer: true
    }
  };
}


function ticketWidthChars(state) {
  return TICKET_WIDTHS[state.appSettings.ticket_width] || 42;
}

function padLine(left, right, width) {
  left = String(left == null ? "" : left);
  right = String(right == null ? "" : right);
  var space = width - left.length - right.length;
  if (space < 1) {
    var maxLeft = Math.max(0, width - right.length - 1);
    left = left.slice(0, maxLeft);
    space = width - left.length - right.length;
  }
  return left + new Array(Math.max(1, space) + 1).join(" ") + right;
}

function centerLine(text, width) {
  text = String(text);
  if (text.length >= width) return text.slice(0, width);
  var total = width - text.length;
  var leftPad = Math.floor(total / 2);
  var rightPad = total - leftPad;
  return new Array(leftPad + 1).join(" ") + text + new Array(rightPad + 1).join(" ");
}

function divider(width, ch) {
  return new Array(width + 1).join(ch || "-");
}

function buildTicketHeader(width, title) {
  return [
    divider(width, "="),
    centerLine(title, width),
    divider(width, "-")
  ];
}

function buildTicketFooter(width, meta) {
  var lines = [divider(width, "-")];
  lines.push(padLine("Fecha", formatDateTime(meta.at || nowISO()), width));
  if (meta.user) lines.push(padLine("Operario", meta.user, width));
  lines.push(divider(width, "="));
  lines.push(centerLine("Gracias por su visita", width));
  return lines;
}

function buildOpenCashTicket(state, register, user) {
  var width = ticketWidthChars(state);
  var lines = buildTicketHeader(width, EVENT_LABELS.open_cash);
  lines.push(padLine("Efectivo inicial", formatMoney(register.initial_cash), width));
  lines.push(divider(width, "-"));
  lines.push(centerLine("Inventario inicial", width));
  register.initial_inventory_snapshot.forEach(function (row) {
    lines.push(padLine(row.name, String(row.counted_stock), width));
  });
  lines = lines.concat(buildTicketFooter(width, { at: register.opened_at, user: user.full_name }));
  return { eventKey: EVENT_KEYS.OPEN_CASH, title: EVENT_LABELS.open_cash, lines: lines };
}

function buildCloseCashTicket(state, register, user, summary) {
  var width = ticketWidthChars(state);
  var lines = buildTicketHeader(width, EVENT_LABELS.close_cash);
  lines.push(padLine("Apertura", formatDateTime(register.opened_at), width));
  lines.push(padLine("Cierre", formatDateTime(register.closed_at), width));
  lines.push(divider(width, "-"));
  lines.push(padLine("Efectivo inicial", formatMoney(register.initial_cash), width));
  lines.push(padLine("Ventas del turno", formatMoney(summary.totalSales), width));
  lines.push(padLine("Efectivo esperado", formatMoney(register.initial_cash + summary.totalSales), width));
  lines.push(padLine("Efectivo contado", formatMoney(register.final_cash), width));
  lines.push(padLine("Diferencia", formatMoney(register.final_cash - (register.initial_cash + summary.totalSales)), width));
  lines.push(divider(width, "-"));
  lines.push(centerLine("Tiempo por mesa", width));
  summary.tableTime.forEach(function (row) {
    lines.push(padLine(row.name, formatDuration(row.seconds), width));
  });
  lines.push(divider(width, "-"));
  lines.push(centerLine("Usuarios en el turno", width));
  summary.userNames.forEach(function (n) { lines.push(centerLine(n, width)); });
  lines.push(divider(width, "-"));
  lines.push(centerLine("Inventario final", width));
  register.final_inventory_snapshot.forEach(function (row) {
    lines.push(padLine(row.name, String(row.counted_stock), width));
  });
  lines = lines.concat(buildTicketFooter(width, { at: register.closed_at, user: user.full_name }));
  return { eventKey: EVENT_KEYS.CLOSE_CASH, title: EVENT_LABELS.close_cash, lines: lines };
}

function buildStartTableTicket(state, table, user) {
  var width = ticketWidthChars(state);
  var lines = buildTicketHeader(width, EVENT_LABELS.start_table);
  lines.push(padLine("Mesa", table.name, width));
  lines.push(padLine("Hora de inicio", formatTime(table.started_at), width));
  lines.push(padLine("Tarifa hora", formatMoney(table.hourly_rate), width));
  lines = lines.concat(buildTicketFooter(width, { at: table.started_at, user: user.full_name }));
  return { eventKey: EVENT_KEYS.START_TABLE, title: EVENT_LABELS.start_table, lines: lines };
}

function buildPayTableTicket(state, table, session, breakdown, user) {
  var width = ticketWidthChars(state);
  var lines = buildTicketHeader(width, EVENT_LABELS.pay_table);
  lines.push(padLine("Mesa", table.name, width));
  lines.push(padLine("Tiempo jugado", formatDuration(breakdown.seconds), width));
  breakdown.segments.forEach(function (s) {
    lines.push(padLine(formatDuration(s.seconds) + " a " + formatMoney(s.rate) + (s.pct ? " " + (s.pct > 0 ? "+" : "") + s.pct + "%" : ""), formatMoney(s.total), width));
  });
  lines.push(padLine("Subtotal tiempo", formatMoney(breakdown.timeTotal), width));
  if (breakdown.items.length) {
    lines.push(divider(width, "-"));
    lines.push(centerLine("Consumo", width));
    breakdown.items.forEach(function (it) {
      lines.push(padLine(it.name + " x" + it.quantity, formatMoney(it.quantity * it.unit_price), width));
    });
    lines.push(padLine("Subtotal consumo", formatMoney(breakdown.itemsTotal), width));
  }
  lines.push(divider(width, "="));
  lines.push(padLine("TOTAL", formatMoney(breakdown.grandTotal), width));
  lines = lines.concat(buildTicketFooter(width, { at: nowISO(), user: user.full_name }));
  return { eventKey: EVENT_KEYS.PAY_TABLE, title: EVENT_LABELS.pay_table, lines: lines };
}

function buildDirectSaleTicket(state, sale, items, user) {
  var width = ticketWidthChars(state);
  var lines = buildTicketHeader(width, EVENT_LABELS.direct_sale);
  items.forEach(function (it) {
    lines.push(padLine(it.name + " x" + it.quantity, formatMoney(it.quantity * it.unit_price), width));
  });
  lines.push(divider(width, "="));
  lines.push(padLine("TOTAL", formatMoney(sale.total), width));
  lines = lines.concat(buildTicketFooter(width, { at: sale.created_at, user: user.full_name }));
  return { eventKey: EVENT_KEYS.DIRECT_SALE, title: EVENT_LABELS.direct_sale, lines: lines };
}

function buildMigrateTicket(state, fromTable, toTable, estimatedTotal, user) {
  var width = ticketWidthChars(state);
  var lines = buildTicketHeader(width, EVENT_LABELS.migrate_table);
  lines.push(centerLine(fromTable.name + "  ->  " + toTable.name, width));
  lines.push(padLine("Hora", formatTime(nowISO()), width));
  lines.push(padLine("Saldo acumulado", formatMoney(estimatedTotal), width));
  lines = lines.concat(buildTicketFooter(width, { at: nowISO(), user: user.full_name }));
  return { eventKey: EVENT_KEYS.MIGRATE_TABLE, title: EVENT_LABELS.migrate_table, lines: lines };
}


// Todo monto calculado cae en monedas de $50; al más cercano, para no favorecer a nadie.
var MONEY_STEP = 50;
function roundMoney(n) { return Math.round(n / MONEY_STEP) * MONEY_STEP; }

function timeToMinutes(t) {
  var parts = t.split(":");
  return parseInt(parts[0], 10) * 60 + parseInt(parts[1], 10);
}

function findActiveSchedule(state, tableId, at) {
  var d = at ? new Date(at) : new Date();
  var dow = d.getDay();
  var minutes = d.getHours() * 60 + d.getMinutes();
  var schedules = state.schedules.filter(function (s) { return s.active; });

  function matches(s) {
    var start = timeToMinutes(s.start_time);
    var end = s.end_time === "23:59" ? 1440 : timeToMinutes(s.end_time);
    // Un horario que cruza medianoche pertenece al día en que empieza.
    var day = end < start && minutes < end ? (dow + 6) % 7 : dow;
    if (s.days_of_week.indexOf(day) === -1) return false;
    return end < start ? minutes >= start || minutes < end : minutes >= start && minutes < end;
  }

  var tableSpecific = schedules.filter(function (s) { return s.table_id === tableId; }).filter(matches);
  if (tableSpecific.length) return tableSpecific[0];
  var global = schedules.filter(function (s) { return !s.table_id; }).filter(matches);
  if (global.length) return global[0];
  return null;
}

function computeEffectiveRate(state, table, at) {
  var schedule = findActiveSchedule(state, table.id, at);
  var pct = 0;
  if (schedule) pct = schedule.kind === "surcharge" ? schedule.percent : -schedule.percent;
  var effective = pct ? roundMoney(table.hourly_rate * (1 + pct / 100)) : table.hourly_rate;
  return { effectiveRate: effective, adjustmentPct: pct, schedule: schedule };
}

function elapsedSecondsForTable(table, atMs) {
  var extra = 0;
  if (table.status === "active" && table.started_at) {
    extra = Math.max(0, ((atMs || Date.now()) - new Date(table.started_at).getTime()) / 1000);
  }
  return table.accumulated_seconds + extra;
}

// Tiempo jugado separado por tarifa: [{ seconds, rate, pct }]. Los tramos ya
// cerrados por una pausa o un cambio de mesa vienen guardados en la sesión.
function playedSegments(state, table, atMs) {
  var session = byId(state.sessions, table.current_session_id);
  var out = ((session && session.segments) || []).map(function (s) { return Object.assign({}, s); });
  function add(seconds, at) {
    if (seconds < 0.001) return;
    var r = computeEffectiveRate(state, table, at);
    var same = out.filter(function (s) { return s.rate === r.effectiveRate && s.pct === r.adjustmentPct; })[0];
    if (same) same.seconds += seconds;
    else out.push({ seconds: seconds, rate: r.effectiveRate, pct: r.adjustmentPct });
  }
  // Pausas hechas antes de existir los tramos: no se sabe su hora, van a la tarifa actual.
  add(table.accumulated_seconds - out.reduce(function (sum, s) { return sum + s.seconds; }, 0), atMs);
  if (table.status === "active" && table.started_at) {
    var t = new Date(table.started_at).getTime();
    while (t < atMs) {
      var next = Math.min(atMs, (Math.floor(t / 60000) + 1) * 60000); // las tarifas cambian en minutos exactos
      add((next - t) / 1000, t);
      t = next;
    }
  }
  return out;
}

// Única fuente de la cuenta: tarjeta, panel, cobro y boleta muestran lo mismo.
function tableBill(state, table, atMs) {
  atMs = atMs || Date.now();
  var session = byId(state.sessions, table.current_session_id);
  var items = (session && session.items) || [];
  var rate = computeEffectiveRate(state, table, atMs);
  var seconds = elapsedSecondsForTable(table, atMs);
  var segments = state.appSettings.rate_mode === "current"
    ? [{ seconds: seconds, rate: rate.effectiveRate, pct: rate.adjustmentPct }]
    : playedSegments(state, table, atMs);
  // Se redondea cada tramo, no el total, para que las líneas sumen y la caja cuadre.
  segments = segments.map(function (s) { return Object.assign({ total: roundMoney((s.seconds / 3600) * s.rate) }, s); });
  var timeTotal = segments.reduce(function (sum, s) { return sum + s.total; }, 0);
  var itemsTotal = items.reduce(function (sum, it) { return sum + it.quantity * it.unit_price; }, 0);
  return {
    seconds: seconds, effectiveRate: rate.effectiveRate, adjustmentPct: rate.adjustmentPct,
    segments: segments, timeTotal: timeTotal, items: items, itemsTotal: itemsTotal, grandTotal: timeTotal + itemsTotal
  };
}

function salesOf(state, registerId) {
  return state.sales.reduce(function (sum, s) { return s.cash_register_id === registerId ? sum + s.total : sum; }, 0);
}

function tablesInUse(state) {
  return state.tables.filter(function (t) { return t.status !== "free"; }).map(function (t) { return t.name; });
}


// review: el administrador debe verlo. Lo que hace un administrador no se marca.
function withLog(state, action, description, userId, review) {
  var user = byId(state.users, userId);
  var entry = {
    id: uid(),
    action: action,
    description: description,
    user_id: userId,
    user_name: user ? user.full_name : "Sin identificar", // sigue legible si se elimina al usuario
    review: !!review && !(user && user.role === "admin"),
    metadata: {},
    created_at: nowISO()
  };
  return state.logs.concat([entry]);
}

function pendingReview(state) {
  return state.logs.filter(function (l) { return l.review && l.created_at > (state.reviewed_at || ""); });
}

function same(v) { return v; }
var PRODUCT_FIELDS = { name: ["nombre", same], category: ["categoría", same], price: ["precio", formatMoney], stock: ["stock", same], low_stock_threshold: ["avisar bajo", same] };
var TABLE_FIELDS = { name: ["nombre", same], hourly_rate: ["tarifa", formatMoney], color: ["paño", same], ball_icon: ["bola", same] };
var USER_FIELDS = {
  full_name: ["nombre", same], username: ["usuario", same], role: ["rol", same],
  active: ["estado", function (v) { return v ? "activo" : "inactivo"; }], password: ["contraseña", function () { return "•••"; }]
};

// "precio $1.200 → $1.500, stock 10 → 8"; vacío si nada cambió.
function changes(before, patch, fields) {
  return Object.keys(fields).filter(function (k) { return k in patch && patch[k] !== before[k]; }).map(function (k) {
    return fields[k][0] + " " + fields[k][1](before[k]) + " → " + fields[k][1](patch[k]);
  }).join(", ");
}

function itemList(items) { return items.map(function (l) { return l.name + " x" + l.quantity; }).join(", "); }

function pausedSeconds(session, atMs) {
  return (session.paused_seconds || 0) + (session.paused_at ? (atMs - new Date(session.paused_at).getTime()) / 1000 : 0);
}
var LONG_PAUSE = 10 * 60; // desde aquí, la pausa de una mesa cobrada se marca para revisar

// Deja en el historial lo que se contó distinto del stock del sistema.
function logCount(state, snapshot, when, actorId) {
  var diff = snapshot.map(function (c) {
    var p = byId(state.products, c.product_id), d = p ? c.counted_stock - p.stock : 0;
    return d ? p.name + (d < 0 ? " faltan " : " sobran ") + Math.abs(d) + " (sistema " + p.stock + ", contado " + c.counted_stock + ")" : "";
  }).filter(Boolean);
  return diff.length ? withLog(state, "count_diff", "Conteo al " + when + " caja: " + diff.join("; "), actorId, true) : state.logs;
}


var actions = {};

actions.login = function (state, username, password) {
  var user = state.users.filter(function (u) {
    return u.username === username && u.password === password && u.active;
  })[0];
  if (!user) {
    var target = state.users.filter(function (u) { return u.username === username; })[0];
    return {
      ok: false, error: "Usuario o contraseña incorrectos",
      state: Object.assign({}, state, { logs: withLog(state, "login_failed", "Entrada rechazada: " + (target ? target.full_name : "usuario desconocido"), null, target && target.role === "admin") })
    };
  }
  var next = Object.assign({}, state, { currentUserId: user.id });
  next.logs = withLog(next, "login", "Entró a la app", user.id);
  return { ok: true, state: next };
};

actions.logout = function (state) {
  return Object.assign({}, state, { currentUserId: null, logs: withLog(state, "logout", "Salió de la app", state.currentUserId) });
};

actions.markReviewed = function (state, actorId) {
  var next = Object.assign({}, state, { reviewed_at: nowISO() });
  next.logs = withLog(next, "history_review", "Revisó " + pendingReview(state).length + " movimientos pendientes", actorId);
  return next;
};

actions.addNotification = function (state, message, userId) {
  var note = { id: uid(), message: message, created_by: userId, created_at: nowISO() };
  var next = Object.assign({}, state, { notifications: state.notifications.concat([note]) });
  next.logs = withLog(next, "notification", "Aviso publicado: " + message, userId);
  return next;
};

actions.addUser = function (state, payload, actorId) {
  var user = {
    id: uid(), username: payload.username, password: payload.password || "1234",
    full_name: payload.full_name, role: payload.role, active: true
  };
  var next = Object.assign({}, state, { users: state.users.concat([user]) });
  next.logs = withLog(next, "user_create", "Usuario creado: " + user.full_name + " (" + user.role + ")", actorId);
  return next;
};

actions.updateUser = function (state, userId, patch, actorId) {
  var what = changes(byId(state.users, userId), patch, USER_FIELDS);
  if (!what) return state;
  var users = state.users.map(function (u) {
    return u.id === userId ? Object.assign({}, u, patch) : u;
  });
  var next = Object.assign({}, state, { users: users });
  next.logs = withLog(next, "user_update", "Usuario editado: " + byId(state.users, userId).full_name + ", " + what, actorId);
  return next;
};

actions.deleteUser = function (state, userId, actorId) {
  var users = state.users.filter(function (u) { return u.id !== userId; });
  var next = Object.assign({}, state, { users: users });
  next.logs = withLog(next, "user_delete", "Usuario eliminado: " + byId(state.users, userId).full_name, actorId);
  return next;
};

actions.openCashRegister = function (state, payload, actorId) {
  var register = {
    id: uid(),
    status: "open",
    opened_at: nowISO(),
    opened_by: actorId,
    initial_cash: payload.initialCash,
    initial_inventory_snapshot: payload.inventorySnapshot,
    closed_at: null, closed_by: null, final_cash: null, final_inventory_snapshot: null,
    users_involved: [actorId],
    notes: payload.notes || ""
  };
  var next = Object.assign({}, state, {
    cashRegisters: state.cashRegisters.concat([register]),
    currentCashRegisterId: register.id
  });
  next.logs = withLog(next, "open_cash", "Apertura de caja con " + formatMoney(payload.initialCash), actorId);
  next.logs = logCount(next, payload.inventorySnapshot, "abrir", actorId);
  var user = byId(next.users, actorId);
  var ticket = buildOpenCashTicket(next, register, user);
  return { state: next, ticket: ticket };
};

actions.closeCashRegister = function (state, payload, actorId) {
  var register = byId(state.cashRegisters, state.currentCashRegisterId);
  // Con mesas abiertas, su cobro quedaría fuera de todo turno.
  var busy = tablesInUse(state);
  if (busy.length) return { error: "Cobra antes de cerrar: " + busy.join(", ") };
  var totalSales = salesOf(state, register.id);

  var sessionsInRegister = state.sessions.filter(function (s) { return s.cash_register_id === register.id; });
  var tableTimeMap = {};
  sessionsInRegister.forEach(function (s) {
    var table = byId(state.tables, s.table_id) || { name: "Mesa eliminada" };
    var seconds = s.accumulated_seconds || 0;
    tableTimeMap[table.name] = (tableTimeMap[table.name] || 0) + seconds;
  });
  var tableTime = Object.keys(tableTimeMap).map(function (name) {
    return { name: name, seconds: tableTimeMap[name] };
  });

  var userNames = register.users_involved.map(function (id) {
    var u = byId(state.users, id);
    return u ? u.full_name : "Usuario desconocido";
  });

  var updatedRegister = Object.assign({}, register, {
    status: "closed",
    closed_at: nowISO(),
    closed_by: actorId,
    final_cash: payload.finalCash,
    final_inventory_snapshot: payload.inventorySnapshot
  });

  var registers = state.cashRegisters.map(function (r) {
    return r.id === register.id ? updatedRegister : r;
  });

  var next = Object.assign({}, state, {
    cashRegisters: registers,
    currentCashRegisterId: null
  });
  var expected = register.initial_cash + totalSales, cashDiff = payload.finalCash - expected;
  next.logs = withLog(next, "close_cash", "Cierre de caja: ventas " + formatMoney(totalSales) + ", esperado " + formatMoney(expected) + ", contado " + formatMoney(payload.finalCash) +
    (cashDiff ? (cashDiff < 0 ? ", faltan " : ", sobran ") + formatMoney(Math.abs(cashDiff)) : ", cuadra"), actorId, cashDiff !== 0);
  next.logs = logCount(next, payload.inventorySnapshot, "cerrar", actorId);

  var summary = { totalSales: totalSales, tableTime: tableTime, userNames: userNames };
  var user = byId(next.users, actorId);
  var ticket = buildCloseCashTicket(next, updatedRegister, user, summary);
  return { state: next, ticket: ticket, summary: summary };
};

actions.trackUserInShift = function (state, actorId) {
  if (!state.currentCashRegisterId) return state;
  var registers = state.cashRegisters.map(function (r) {
    if (r.id !== state.currentCashRegisterId) return r;
    if (r.users_involved.indexOf(actorId) !== -1) return r;
    return Object.assign({}, r, { users_involved: r.users_involved.concat([actorId]) });
  });
  return Object.assign({}, state, { cashRegisters: registers });
};

actions.updateTable = function (state, tableId, patch, actorId) {
  var what = changes(byId(state.tables, tableId), patch, TABLE_FIELDS);
  if (!what) return state;
  var tables = state.tables.map(function (t) {
    return t.id === tableId ? Object.assign({}, t, patch) : t;
  });
  var next = Object.assign({}, state, { tables: tables });
  next.logs = withLog(next, "table_update", "Mesa editada: " + byId(state.tables, tableId).name + ", " + what, actorId);
  return next;
};

actions.addTable = function (state, payload, actorId) {
  var table = {
    id: uid(), name: payload.name, color: payload.color, ball_icon: payload.ball_icon,
    hourly_rate: payload.hourly_rate || 6000, status: "free", started_at: null,
    accumulated_seconds: 0, current_session_id: null, current_cash_register_id: null,
    sort_order: state.tables.length + 1
  };
  var next = Object.assign({}, state, { tables: state.tables.concat([table]) });
  next.logs = withLog(next, "table_create", "Mesa creada: " + table.name + ", " + formatMoney(table.hourly_rate) + " / hora", actorId);
  return next;
};

actions.deleteTable = function (state, tableId, actorId) {
  var tables = state.tables.filter(function (t) { return t.id !== tableId; });
  var next = Object.assign({}, state, { tables: tables });
  next.logs = withLog(next, "table_delete", "Mesa eliminada: " + byId(state.tables, tableId).name, actorId, true);
  return next;
};

actions.startTable = function (state, tableId, actorId) {
  if (!state.currentCashRegisterId) {
    return { error: "Debes abrir caja antes de iniciar una mesa" };
  }
  var table = byId(state.tables, tableId);
  var session = {
    id: uid(), table_id: tableId, cash_register_id: state.currentCashRegisterId,
    started_at: nowISO(), ended_at: null, started_by: actorId, ended_by: null,
    accumulated_seconds: 0, rate_applied: null, schedule_adjustment_pct: 0,
    time_total: 0, items_total: 0, grand_total: 0, items: [], migration_history: [], status: "open"
  };
  var tables = state.tables.map(function (t) {
    if (t.id !== tableId) return t;
    return Object.assign({}, t, {
      status: "active", started_at: session.started_at, accumulated_seconds: 0,
      current_session_id: session.id, current_cash_register_id: state.currentCashRegisterId
    });
  });
  var next = Object.assign({}, state, { tables: tables, sessions: state.sessions.concat([session]) });
  next = actions.trackUserInShift(next, actorId);
  next.logs = withLog(next, "start_table", "Mesa iniciada: " + table.name, actorId);
  var user = byId(next.users, actorId);
  var updatedTable = byId(tables, tableId);
  var ticket = buildStartTableTicket(next, updatedTable, user);
  return { state: next, ticket: ticket };
};

actions.pauseTable = function (state, tableId, actorId) {
  var table = byId(state.tables, tableId);
  if (table.status !== "active") return { state: state };
  var now = Date.now();
  var elapsedNow = elapsedSecondsForTable(table, now);
  var segments = playedSegments(state, table, now);
  var tables = state.tables.map(function (t) {
    if (t.id !== tableId) return t;
    return Object.assign({}, t, { status: "paused", started_at: null, accumulated_seconds: elapsedNow });
  });
  var sessions = state.sessions.map(function (s) {
    return s.id === table.current_session_id ? Object.assign({}, s, { accumulated_seconds: elapsedNow, segments: segments, paused_at: new Date(now).toISOString() }) : s;
  });
  var next = Object.assign({}, state, { tables: tables, sessions: sessions });
  next.logs = withLog(next, "pause_table", "Mesa pausada: " + table.name + ", con " + formatDuration(elapsedNow) + " de juego", actorId);
  return { state: next };
};

actions.resumeTable = function (state, tableId, actorId) {
  var table = byId(state.tables, tableId);
  if (table.status !== "paused") return { state: state };
  var tables = state.tables.map(function (t) {
    return t.id === tableId ? Object.assign({}, t, { status: "active", started_at: nowISO() }) : t;
  });
  var session = byId(state.sessions, table.current_session_id), now = Date.now();
  var stopped = pausedSeconds(session, now);
  var sessions = state.sessions.map(function (s) { return s === session ? Object.assign({}, s, { paused_seconds: stopped, paused_at: null }) : s; });
  var next = Object.assign({}, state, { tables: tables, sessions: sessions });
  next.logs = withLog(next, "resume_table", "Mesa reanudada: " + table.name + ", estuvo " + formatDuration(stopped - (session.paused_seconds || 0)) + " en pausa", actorId);
  return { state: next };
};

actions.sellToTable = function (state, tableId, cartItems, actorId) {
  var table = byId(state.tables, tableId);
  if (!table.current_session_id) return { error: "La mesa no tiene una sesión activa" };
  var products = state.products.slice();
  var lineItems = [];
  for (var i = 0; i < cartItems.length; i++) {
    var ci = cartItems[i];
    var product = byId(products, ci.productId);
    if (!product || product.stock < ci.quantity) {
      return { error: "Stock insuficiente para " + (product ? product.name : ci.productId) };
    }
    lineItems.push({ product_id: product.id, name: product.name, quantity: ci.quantity, unit_price: product.price });
  }
  products = products.map(function (p) {
    var line = lineItems.filter(function (li) { return li.product_id === p.id; })[0];
    if (!line) return p;
    return Object.assign({}, p, { stock: p.stock - line.quantity });
  });
  var sessions = state.sessions.map(function (s) {
    if (s.id !== table.current_session_id) return s;
    return Object.assign({}, s, { items: (s.items || []).concat(lineItems) });
  });
  var next = Object.assign({}, state, { products: products, sessions: sessions });
  next = actions.trackUserInShift(next, actorId);
  next.logs = withLog(next, "sell_to_table", "Venta a " + table.name + ": " + itemList(lineItems), actorId);
  return { state: next };
};

actions.migrateTable = function (state, fromTableId, toTableId, actorId) {
  var fromTable = byId(state.tables, fromTableId);
  var toTable = byId(state.tables, toTableId);
  if (!fromTable || !toTable) return { error: "Mesa no encontrada" };
  if (toTable.status !== "free") return { error: "La mesa de destino no está libre" };
  if (fromTable.status === "free") return { error: "La mesa de origen no está en uso" };

  var session = byId(state.sessions, fromTable.current_session_id);
  var now = Date.now();
  var bill = tableBill(state, fromTable, now);
  var segments = playedSegments(state, fromTable, now); // lo jugado aquí conserva la tarifa de esta mesa
  var elapsedNow = bill.seconds;

  var migrationEntry = { from_table_id: fromTableId, to_table_id: toTableId, at: nowISO() };

  var tables = state.tables.map(function (t) {
    if (t.id === fromTableId) {
      return Object.assign({}, t, {
        status: "free", started_at: null, accumulated_seconds: 0,
        current_session_id: null, current_cash_register_id: null
      });
    }
    if (t.id === toTableId) {
      return Object.assign({}, t, {
        status: fromTable.status, started_at: fromTable.status === "active" ? nowISO() : null,
        accumulated_seconds: elapsedNow, current_session_id: fromTable.current_session_id,
        current_cash_register_id: fromTable.current_cash_register_id
      });
    }
    return t;
  });

  var sessions = state.sessions.map(function (s) {
    if (s.id !== session.id) return s;
    return Object.assign({}, s, {
      table_id: toTableId, accumulated_seconds: elapsedNow, segments: segments,
      migration_history: (s.migration_history || []).concat([migrationEntry])
    });
  });

  var next = Object.assign({}, state, { tables: tables, sessions: sessions });
  next = actions.trackUserInShift(next, actorId);
  next.logs = withLog(next, "migrate_table", "Migración: " + fromTable.name + " -> " + toTable.name, actorId);
  var user = byId(next.users, actorId);
  var ticket = buildMigrateTicket(next, fromTable, toTable, bill.grandTotal, user);
  return { state: next, ticket: ticket };
};

actions.payTable = function (state, tableId, actorId, atMs) {
  var table = byId(state.tables, tableId);
  if (table.status === "free") return { error: "La mesa ya está libre" };
  var session = byId(state.sessions, table.current_session_id);
  var bill = tableBill(state, table, atMs);

  var stopped = pausedSeconds(session, Date.now());

  var updatedSession = Object.assign({}, session, {
    paused_seconds: stopped, paused_at: null, ended_at: nowISO(), ended_by: actorId, accumulated_seconds: bill.seconds, segments: bill.segments,
    rate_applied: bill.effectiveRate, schedule_adjustment_pct: bill.adjustmentPct,
    time_total: bill.timeTotal, items_total: bill.itemsTotal, grand_total: bill.grandTotal, status: "paid"
  });
  var sessions = state.sessions.map(function (s) { return s.id === session.id ? updatedSession : s; });

  var sale = {
    id: uid(), kind: "table", table_id: tableId, session_id: session.id,
    cash_register_id: state.currentCashRegisterId, total: bill.grandTotal,
    created_by: actorId, created_at: nowISO(), items: bill.items
  };

  var tables = state.tables.map(function (t) {
    if (t.id !== tableId) return t;
    return Object.assign({}, t, {
      status: "free", started_at: null, accumulated_seconds: 0,
      current_session_id: null, current_cash_register_id: null
    });
  });

  var next = Object.assign({}, state, { sessions: sessions, tables: tables, sales: state.sales.concat([sale]) });
  next = actions.trackUserInShift(next, actorId);
  next.logs = withLog(next, "pay_table", "Mesa pagada: " + table.name + ", " + formatMoney(bill.grandTotal) + ", " + formatDuration(bill.seconds) + " de juego" +
    (stopped >= 1 ? " y " + formatDuration(stopped) + " en pausa" : ""), actorId, stopped >= LONG_PAUSE);

  var user = byId(next.users, actorId);
  var ticket = buildPayTableTicket(next, table, updatedSession, bill, user);
  return { state: next, ticket: ticket };
};

actions.directSale = function (state, cartItems, actorId) {
  if (!state.currentCashRegisterId) return { error: "Debes abrir caja antes de vender" };
  var products = state.products.slice();
  var lineItems = [];
  for (var i = 0; i < cartItems.length; i++) {
    var ci = cartItems[i];
    var product = byId(products, ci.productId);
    if (!product || product.stock < ci.quantity) {
      return { error: "Stock insuficiente para " + (product ? product.name : ci.productId) };
    }
    lineItems.push({ product_id: product.id, name: product.name, quantity: ci.quantity, unit_price: product.price });
  }
  products = products.map(function (p) {
    var line = lineItems.filter(function (li) { return li.product_id === p.id; })[0];
    if (!line) return p;
    return Object.assign({}, p, { stock: p.stock - line.quantity });
  });
  var total = lineItems.reduce(function (sum, it) { return sum + it.quantity * it.unit_price; }, 0);
  var sale = {
    id: uid(), kind: "direct", table_id: null, session_id: null,
    cash_register_id: state.currentCashRegisterId, total: total,
    created_by: actorId, created_at: nowISO(), items: lineItems
  };
  var next = Object.assign({}, state, { products: products, sales: state.sales.concat([sale]) });
  next = actions.trackUserInShift(next, actorId);
  next.logs = withLog(next, "direct_sale", "Venta directa: " + itemList(lineItems) + ", " + formatMoney(total), actorId);
  var user = byId(next.users, actorId);
  var ticket = buildDirectSaleTicket(next, sale, lineItems, user);
  return { state: next, ticket: ticket };
};

actions.addProduct = function (state, payload, actorId) {
  var product = {
    id: uid(), name: payload.name, category: payload.category || "general",
    price: payload.price, stock: payload.stock, low_stock_threshold: payload.low_stock_threshold || 15
  };
  var next = Object.assign({}, state, { products: state.products.concat([product]) });
  next.logs = withLog(next, "product_create", "Producto creado: " + product.name + ", " + formatMoney(product.price) + ", stock " + product.stock, actorId);
  return next;
};

// Única vía de un empleado para tocar el stock: exige motivo y queda por revisar.
actions.adjustStock = function (state, productId, delta, reason, actorId) {
  var product = byId(state.products, productId), stock = product.stock + delta;
  if (!delta || !reason) return { error: "Falta la cantidad o el motivo" };
  if (stock < 0) return { error: "Solo quedan " + product.stock + " de " + product.name };
  var next = Object.assign({}, state, { products: state.products.map(function (p) { return p === product ? Object.assign({}, p, { stock: stock }) : p; }) });
  next = actions.trackUserInShift(next, actorId);
  next.logs = withLog(next, "stock_adjust", product.name + ": " + (delta < 0 ? "quitó " : "agregó ") + Math.abs(delta) + " (" + product.stock + " → " + stock + "). Motivo: " + reason, actorId, true);
  return { state: next };
};

actions.updateProduct = function (state, productId, patch, actorId) {
  var what = changes(byId(state.products, productId), patch, PRODUCT_FIELDS);
  if (!what) return state;
  var products = state.products.map(function (p) {
    return p.id === productId ? Object.assign({}, p, patch) : p;
  });
  var next = Object.assign({}, state, { products: products });
  next.logs = withLog(next, "product_update", "Producto editado: " + byId(state.products, productId).name + ", " + what, actorId);
  return next;
};

actions.deleteProduct = function (state, productId, actorId) {
  var products = state.products.filter(function (p) { return p.id !== productId; });
  var next = Object.assign({}, state, { products: products });
  next.logs = withLog(next, "product_delete", "Producto eliminado: " + byId(state.products, productId).name + ", con stock " + byId(state.products, productId).stock, actorId);
  return next;
};

actions.addReservation = function (state, payload, actorId) {
  var reservation = {
    id: uid(), table_id: payload.table_id, customer_name: payload.customer_name,
    reservation_date: payload.reservation_date, start_time: payload.start_time,
    end_time: payload.end_time, notes: payload.notes || "", created_by: actorId, created_at: nowISO()
  };
  var next = Object.assign({}, state, { reservations: state.reservations.concat([reservation]) });
  next.logs = withLog(next, "reservation_create", "Reserva creada para " + reservation.customer_name + ", " + reservation.reservation_date + " a las " + reservation.start_time, actorId);
  return next;
};

actions.deleteReservation = function (state, reservationId, actorId) {
  var reservations = state.reservations.filter(function (r) { return r.id !== reservationId; });
  var next = Object.assign({}, state, { reservations: reservations });
  next.logs = withLog(next, "reservation_delete", "Reserva eliminada: " + byId(state.reservations, reservationId).customer_name, actorId);
  return next;
};

function scheduleText(s) {
  return (s.kind === "surcharge" ? "+" : "-") + s.percent + "% " + s.days_of_week.map(function (d) { return DAYS_LABELS[d]; }).join(", ") + " de " + s.start_time + " a " + s.end_time;
}

actions.addSchedule = function (state, payload, actorId) {
  var schedule = {
    id: uid(), scope: payload.table_id ? "table" : "global", table_id: payload.table_id || null,
    days_of_week: payload.days_of_week, start_time: payload.start_time, end_time: payload.end_time,
    kind: payload.kind, percent: payload.percent, active: true
  };
  var next = Object.assign({}, state, { schedules: state.schedules.concat([schedule]) });
  next.logs = withLog(next, "schedule_create", "Horario creado: " + scheduleText(schedule), actorId);
  return next;
};

actions.deleteSchedule = function (state, scheduleId, actorId) {
  var schedules = state.schedules.filter(function (s) { return s.id !== scheduleId; });
  var next = Object.assign({}, state, { schedules: schedules });
  next.logs = withLog(next, "schedule_delete", "Horario eliminado: " + scheduleText(byId(state.schedules, scheduleId)), actorId);
  return next;
};

actions.updatePrintSetting = function (state, eventKey, mode, actorId) {
  var printSettings = Object.assign({}, state.printSettings);
  printSettings[eventKey] = mode;
  var next = Object.assign({}, state, { printSettings: printSettings });
  next.logs = withLog(next, "print_setting_update", "Impresión " + EVENT_LABELS[eventKey] + ": " + PRINT_MODE_OPTIONS.filter(function (o) { return o.value === mode; })[0].label.toLowerCase(), actorId);
  return next;
};

actions.setRateMode = function (state, mode, actorId) {
  var next = Object.assign({}, state, { appSettings: Object.assign({}, state.appSettings, { rate_mode: mode }) });
  next.logs = withLog(next, "rate_mode_update", "Cobro al cambiar de horario: " + RATE_MODES[mode].label.toLowerCase(), actorId);
  return next;
};

var SETTING_LABELS = {
  theme: "tema", motion: "animaciones", primary_color: "color de botones", accent_color: "color de detalles", secondary_color: "color de avisos",
  ticket_width: "ancho del papel", printer_method: "forma de imprimir", printer_baud: "velocidad de la impresora", printer_cut: "corte de papel", printer_drawer: "gaveta"
};

actions.updateAppSettings = function (state, patch, actorId) {
  var next = Object.assign({}, state, { appSettings: Object.assign({}, state.appSettings, patch) });
  var text = "Ajuste cambiado: " + Object.keys(patch).map(function (k) { return SETTING_LABELS[k] || k; }).join(", ");
  var last = state.logs[state.logs.length - 1];
  next.logs = withLog(next, "app_settings_update", text, actorId);
  // Arrastrar el selector de color dispara decenas de cambios: se deja uno.
  if (last && last.description === text && last.user_id === actorId) {
    next.logs = state.logs.slice(0, -1).concat([Object.assign(next.logs.pop(), { id: last.id })]);
  }
  return next;
};

actions.setClientMode = function (state, mode) {
  return Object.assign({}, state, { clientMode: mode });
};


var PRINT_MODE_OPTIONS = [
  { value: "ask", label: "Preguntar" },
  { value: "auto", label: "Automática" },
  { value: "off", label: "No imprimir" }
];

return { actions, tableBill, seedState };
}
