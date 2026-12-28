//! Lógica de negocio de 7 Oriente: cuentas, caja, inventario, historial y boletas.
//!
//! Es el port de `referencia/logica.js`. Da exactamente el mismo resultado que el original;
//! los permisos y la validación de lo que llega de la pantalla están en `permisos.rs`.

#![forbid(unsafe_code)]

use chrono::{DateTime, Datelike, Local, SecondsFormat, TimeZone, Timelike, Utc};
use serde_json::{Map, Value, json};

type Res<T> = Result<T, String>;

/// Lo que el original toma de fuera: la hora, los ids y cómo se comparan las claves.
pub struct Env<'a> {
    pub now: i64,
    pub uid: &'a mut dyn FnMut() -> String,
    pub verify: &'a dyn Fn(&str, &str) -> bool,
}

/// Resultado de una acción. `changed` indica si `state` debe guardarse.
pub struct Reply {
    pub changed: bool,
    pub body: Map<String, Value>,
}

/// Port of `dispatch` (`logica.js:11`).
pub fn dispatch(mut state: Value, action: String, args: Value, now: f64) -> Result<Value, String> {
    let mut count = 0;
    let mut uid = || {
        count += 1;
        format!("id{count}")
    };
    let mut env = Env {
        now: now as i64,
        uid: &mut uid,
        verify: &|stored, typed| stored == typed,
    };
    let args = args.as_array().cloned().unwrap_or_default();
    let reply = run(&mut state, &action, &args, &mut env)?;
    let mut body = reply.body;
    if reply.changed {
        // Orden del original: { ok, error, state } al entrar; { state, ticket, summary } en el resto.
        let at = if body.contains_key("ok") { body.len() } else { 0 };
        body.shift_insert(at, "state".into(), state);
    }
    Ok(Value::Object(body))
}

/// Port of `bill` (`logica.js:23`).
pub fn bill(state: Value, table: Value, at: f64) -> Result<Value, String> {
    table_bill(&state, &table, at as i64)
}

// ---------------------------------------------------------------- valores

pub fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

/// Un entero se escribe sin decimales, como en JavaScript.
pub fn num(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9e15 { json!(n as i64) } else { json!(n) }
}

pub fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(_) => match num(f(v)) {
            Value::Number(n) => n.to_string(),
            other => other.to_string(),
        },
        other => other.to_string(),
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(_) => f(v) != 0.0,
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn same(a: &Value, b: &Value) -> bool {
    if a.is_number() && b.is_number() { f(a) == f(b) } else { a == b }
}

pub fn list<'a>(state: &'a Value, name: &str) -> &'a [Value] {
    state[name].as_array().map_or(&[], Vec::as_slice)
}

pub fn push(state: &mut Value, name: &str, item: Value) -> Res<()> {
    state[name].as_array_mut().ok_or_else(|| format!("Falta la lista {name}"))?.push(item);
    Ok(())
}

fn index(state: &Value, name: &str, id: &Value) -> Option<usize> {
    list(state, name).iter().position(|e| e["id"] == *id)
}

pub fn find<'a>(state: &'a Value, name: &str, id: &Value) -> Option<&'a Value> {
    index(state, name, id).map(|i| &state[name][i])
}

fn need<'a>(state: &'a Value, name: &str, id: &Value) -> Res<&'a Value> {
    find(state, name, id).ok_or_else(|| format!("No existe {} en {name}", text(id)))
}

/// `Object.assign` sobre el elemento con ese id.
pub fn update(state: &mut Value, name: &str, id: &Value, patch: &Value) {
    if let Some(i) = index(state, name, id) {
        assign(&mut state[name][i], patch);
    }
}

fn assign(target: &mut Value, patch: &Value) {
    if let (Some(t), Some(p)) = (target.as_object_mut(), patch.as_object()) {
        for (k, v) in p {
            t.insert(k.clone(), v.clone());
        }
    }
}

fn remove(state: &mut Value, name: &str, id: &Value) {
    if let Some(l) = state[name].as_array_mut() {
        l.retain(|e| e["id"] != *id);
    }
}

fn or<'a>(v: &'a Value, other: &'a Value) -> &'a Value {
    if truthy(v) { v } else { other }
}

// ---------------------------------------------------------------- formatos

pub fn iso(ms: i64) -> String {
    Utc.timestamp_millis_opt(ms).single().unwrap_or_default().to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn millis(v: &Value) -> f64 {
    v.as_str()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map_or(f64::NAN, |d| d.timestamp_millis() as f64)
}

fn local(ms: i64) -> DateTime<Local> {
    Utc.timestamp_millis_opt(ms).single().unwrap_or_default().with_timezone(&Local)
}

fn js_round(n: f64) -> f64 {
    (n + 0.5).floor()
}

pub fn money(n: f64) -> String {
    let n = js_round(n) as i64;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "$-" } else { "$" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

fn clock_time(d: &DateTime<Local>) -> String {
    let (pm, hour) = d.hour12();
    format!("{hour:02}:{:02} {}. m.", d.minute(), if pm { "p" } else { "a" })
}

fn date_time(v: &Value) -> String {
    if !truthy(v) {
        return "—".into();
    }
    let d = local(millis(v) as i64);
    format!("{:02}-{:02}-{}, {}", d.day(), d.month(), d.year(), clock_time(&d))
}

fn duration(seconds: f64) -> String {
    let s = seconds.floor().max(0.0) as i64;
    format!("{:02}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
}

// ---------------------------------------------------------------- boletas

fn units(s: &str) -> usize {
    s.encode_utf16().count()
}

fn cut(s: &str, len: usize) -> String {
    String::from_utf16_lossy(&s.encode_utf16().take(len).collect::<Vec<_>>())
}

fn width(state: &Value) -> usize {
    if state["appSettings"]["ticket_width"] == "58mm" { 32 } else { 35 }
}

struct Ticket {
    width: usize,
    key: &'static str,
    title: &'static str,
    lines: Vec<String>,
}

impl Ticket {
    fn new(state: &Value, key: &'static str, title: &'static str) -> Self {
        let mut t = Ticket {
            width: width(state),
            key,
            title,
            lines: vec![],
        };
        t.rule('=');
        t.center(title);
        t.rule('-');
        t
    }
    fn rule(&mut self, c: char) {
        self.lines.push(c.to_string().repeat(self.width));
    }
    fn center(&mut self, s: &str) {
        let len = units(s);
        self.lines.push(if len >= self.width {
            cut(s, self.width)
        } else {
            let left = (self.width - len) / 2;
            format!("{}{s}{}", " ".repeat(left), " ".repeat(self.width - len - left))
        });
    }
    fn pair(&mut self, left: &str, right: &str) {
        let r = units(right);
        let left = if units(left) + r + 1 > self.width {
            cut(left, self.width.saturating_sub(r + 1))
        } else {
            left.into()
        };
        let space = self.width.saturating_sub(units(&left) + r).max(1);
        self.lines.push(format!("{left}{}{right}", " ".repeat(space)));
    }
    fn bills(&mut self, detail: &Value) {
        for row in detail.as_array().into_iter().flatten() {
            let value = f(&row["value"]);
            self.pair(&format!("{} x {}", text(&row["count"]), money(value)), &money(value * f(&row["count"])));
        }
    }
    fn count(&mut self, title: &str, snapshot: &Value) {
        self.rule('-');
        self.center(title);
        for row in snapshot.as_array().into_iter().flatten() {
            self.pair(&text(&row["name"]), &text(&row["counted_stock"]));
        }
    }
    fn items(&mut self, items: &[Value]) {
        for it in items {
            self.pair(
                &format!("{} x{}", text(&it["name"]), text(&it["quantity"])),
                &money(f(&it["quantity"]) * f(&it["unit_price"])),
            );
        }
    }
    fn finish(mut self, at: &Value, user: &Value) -> Value {
        // La fecha va arriba de todo, justo bajo el logo.
        let d = local(millis(at) as i64);
        let stamp = format!("{:02}/{:02}/{} {:02}:{:02}", d.day(), d.month(), d.year(), d.hour(), d.minute());
        let head = self.lines.len();
        self.center(&stamp);
        self.lines[..=head].rotate_right(1);
        self.rule('-');
        if truthy(&user["full_name"]) {
            self.pair("Operario", &text(&user["full_name"]));
        }
        self.rule('=');
        self.center("Gracias por su visita");
        json!({ "eventKey": self.key, "title": self.title, "lines": self.lines })
    }
}

// ---------------------------------------------------------------- tarifas y cuenta

/// Todo monto calculado cae en monedas de $50; al más cercano, para no favorecer a nadie.
fn round_money(n: f64) -> f64 {
    js_round(n / 50.0) * 50.0
}

fn minutes(v: &Value) -> i64 {
    let mut p = v.as_str().unwrap_or("").split(':').map(|n| n.parse::<i64>().unwrap_or(0));
    p.next().unwrap_or(0) * 60 + p.next().unwrap_or(0)
}

fn matches(s: &Value, at: &DateTime<Local>) -> bool {
    let now = i64::from(at.hour() * 60 + at.minute());
    let dow = i64::from(at.weekday().num_days_from_sunday());
    let start = minutes(&s["start_time"]);
    let end = if s["end_time"] == "23:59" { 1440 } else { minutes(&s["end_time"]) };
    // Un horario que cruza medianoche pertenece al día en que empieza.
    let day = if end < start && now < end { (dow + 6) % 7 } else { dow };
    if !s["days_of_week"].as_array().is_some_and(|d| d.iter().any(|x| x.as_i64() == Some(day))) {
        return false;
    }
    if end < start { now >= start || now < end } else { now >= start && now < end }
}

/// (tarifa vigente, porcentaje aplicado)
fn rate(state: &Value, table: &Value, at: i64) -> (f64, f64) {
    let at = local(at);
    let active = |own: bool| {
        list(state, "schedules")
            .iter()
            .find(|s| truthy(&s["active"]) && (if own { s["table_id"] == table["id"] } else { !truthy(&s["table_id"]) }) && matches(s, &at))
    };
    let pct = active(true)
        .or_else(|| active(false))
        .map_or(0.0, |s| if s["kind"] == "surcharge" { f(&s["percent"]) } else { -f(&s["percent"]) });
    let hourly = f(&table["hourly_rate"]);
    (if pct == 0.0 { hourly } else { round_money(hourly * (1.0 + pct / 100.0)) }, pct)
}

fn running_since(table: &Value) -> Option<f64> {
    (table["status"] == "active" && truthy(&table["started_at"])).then(|| millis(&table["started_at"]))
}

fn elapsed(table: &Value, at: i64) -> f64 {
    f(&table["accumulated_seconds"]) + running_since(table).map_or(0.0, |t| ((at as f64 - t) / 1000.0).max(0.0))
}

/// Tiempo jugado separado por tarifa. Los tramos ya cerrados por una pausa o un
/// cambio de mesa vienen guardados en la sesión.
fn segments(state: &Value, table: &Value, at: i64) -> Vec<Value> {
    let mut out = find(state, "sessions", &table["current_session_id"])
        .and_then(|s| s["segments"].as_array().cloned())
        .unwrap_or_default();
    let add = |out: &mut Vec<Value>, seconds: f64, when: i64| {
        if seconds < 0.001 {
            return;
        }
        let (r, pct) = rate(state, table, when);
        match out.iter_mut().find(|s| f(&s["rate"]) == r && f(&s["pct"]) == pct) {
            Some(s) => s["seconds"] = num(f(&s["seconds"]) + seconds),
            None => out.push(json!({ "seconds": num(seconds), "rate": num(r), "pct": num(pct) })),
        }
    };
    // Pausas hechas antes de existir los tramos: no se sabe su hora, van a la tarifa actual.
    let known = out.iter().fold(0.0, |sum, s| sum + f(&s["seconds"]));
    add(&mut out, f(&table["accumulated_seconds"]) - known, at);
    if let Some(start) = running_since(table) {
        let mut t = start as i64;
        while t < at {
            let next = at.min((t.div_euclid(60_000) + 1) * 60_000); // las tarifas cambian en minutos exactos
            add(&mut out, (next - t) as f64 / 1000.0, t);
            t = next;
        }
    }
    out
}

fn table_bill(state: &Value, table: &Value, at: i64) -> Res<Value> {
    let items = find(state, "sessions", &table["current_session_id"])
        .and_then(|s| s["items"].as_array().cloned())
        .unwrap_or_default();
    let (effective, pct) = rate(state, table, at);
    let seconds = elapsed(table, at);
    let parts = if state["appSettings"]["rate_mode"] == "current" {
        vec![json!({ "seconds": num(seconds), "rate": num(effective), "pct": num(pct) })]
    } else {
        segments(state, table, at)
    };
    // Tiempo mínimo de juego: lo que falte se cobra a la última tarifa.
    let mut parts = parts;
    let missing = f(&state["appSettings"]["min_minutes"]) * 60.0 - seconds;
    if missing > 0.0 {
        match parts.last_mut() {
            Some(p) => p["seconds"] = num(f(&p["seconds"]) + missing),
            None => parts.push(json!({ "seconds": num(missing), "rate": num(effective), "pct": num(pct) })),
        }
    }
    // Se redondea cada tramo, no el total, para que las líneas sumen y la caja cuadre.
    let parts: Vec<Value> = parts
        .iter()
        .map(|s| {
            let mut line = json!({ "total": num(round_money(f(&s["seconds"]) / 3600.0 * f(&s["rate"]))) });
            assign(&mut line, s);
            line
        })
        .collect();
    let time_total = parts.iter().fold(0.0, |sum, s| sum + f(&s["total"]));
    let items_total = items.iter().fold(0.0, |sum, i| sum + f(&i["quantity"]) * f(&i["unit_price"]));
    Ok(json!({
        "seconds": num(seconds), "effectiveRate": num(effective), "adjustmentPct": num(pct), "segments": parts,
        "timeTotal": num(time_total), "items": items, "itemsTotal": num(items_total), "grandTotal": num(time_total + items_total)
    }))
}

fn sales_of(state: &Value, register: &Value) -> f64 {
    list(state, "sales")
        .iter()
        .filter(|s| s["cash_register_id"] == *register)
        .fold(0.0, |sum, s| sum + f(&s["total"]))
}

/// Efectivo que entró a la caja en un turno. Una venta sin detalle de pago es toda en efectivo; una
/// fiada cuenta en el turno en que se paga. Suma los ingresos y resta los retiros.
pub fn cash_of(state: &Value, register: &Value) -> f64 {
    let sales = list(state, "sales").iter().filter(|s| s[if truthy(&s["client_id"]) { "paid_register_id" } else { "cash_register_id" }] == *register);
    let moves = find(state, "cashRegisters", register).and_then(|r| r["moves"].as_array()).into_iter().flatten();
    sales.fold(0.0, |sum, s| sum + f(if s["payments"].is_null() { &s["total"] } else { &s["payments"]["cash"] }))
        + moves.fold(0.0, |sum, m| sum + if m["kind"] == "in" { f(&m["amount"]) } else { -f(&m["amount"]) })
}

/// Cómo se pagó una venta: medios de pago, propina, mesero o cliente que queda debiendo.
fn payment(state: &Value, total: f64, extra: &Value) -> Res<Value> {
    if extra.is_null() {
        return Ok(json!({}));
    }
    let mut out = extra.clone();
    if let Some(parts) = extra["split"].as_array() {
        let clients: Vec<&Value> = parts.iter().map(|p| &p["client_id"]).filter(|c| truthy(c)).collect();
        for c in &clients {
            need(state, "clients", c)?;
        }
        if parts.len() != 2 || clients.is_empty() || (clients.len() == 2 && clients[0] == clients[1]) {
            return Err("Elige dos clientes distintos, o un cliente y un pago".into());
        }
        if truthy(&extra["tip"]) || parts.iter().any(|p| f(&p["amount"]) < 0.0 || f(&p["amount"]).fract() != 0.0 || !truthy(&p["client_id"]) && !["cash", "debit", "credit", "transfer"].contains(&text(&p["method"]).as_str())) {
            return Err("Hay una parte de la división que no es válida".into());
        }
        let sum = parts.iter().fold(0.0, |sum, p| sum + f(&p["amount"]));
        if sum != total {
            return Err(format!("Las dos partes suman {} y la cuenta es {}", money(sum), money(total)));
        }
    } else if truthy(&extra["client_id"]) {
        need(state, "clients", &extra["client_id"])?;
        assign(&mut out, &json!({ "payments": { "cash": 0, "debit": 0, "credit": 0, "transfer": 0 }, "status": "open" }));
    } else {
        let paid = ["cash", "debit", "credit", "transfer"].iter().fold(0.0, |sum, k| sum + f(&extra["payments"][k]));
        if paid != total + f(&extra["tip"]) {
            return Err(format!("Los pagos suman {} y la cuenta es {}", money(paid), money(total + f(&extra["tip"]))));
        }
    }
    if truthy(&extra["waiter_id"]) {
        need(state, "waiters", &extra["waiter_id"])?;
    }
    Ok(out)
}

/// Guarda el cobro: una venta, o dos si se divide. Los productos van solo en la primera, para no contarlos dos veces.
/// Devuelve a quién se cargó, para el historial y la boleta.
fn record_sale(state: &mut Value, env: &mut Env, mut sale: Value, paid: &Value, place: &str) -> Res<String> {
    let name = |state: &Value, id: &Value| find(state, "clients", id).map_or_else(String::new, |c| text(&c["name"]));
    let Some(parts) = paid["split"].as_array() else {
        assign(&mut sale, paid);
        let who = if truthy(&paid["client_id"]) { format!("A cuenta de {}", name(state, &paid["client_id"])) } else { String::new() };
        push(state, "sales", sale)?;
        return Ok(who);
    };
    let group = sale["id"].clone();
    let mut who = vec![];
    for (i, p) in parts.iter().enumerate() {
        let mut part = sale.clone();
        let mut payments = json!({ "cash": 0, "debit": 0, "credit": 0, "transfer": 0 });
        let label = if truthy(&p["client_id"]) {
            part["client_id"] = p["client_id"].clone();
            if f(&p["amount"]) > 0.0 {
                part["status"] = json!("open");
            }
            name(state, &p["client_id"])
        } else {
            let method = text(&p["method"]);
            payments[&method] = p["amount"].clone();
            "pagado".into()
        };
        part["total"] = p["amount"].clone();
        part["payments"] = payments;
        part["group"] = group.clone();
        part["ref"] = json!(format!("{place} (dividida)"));
        if i > 0 {
            part["id"] = json!((env.uid)());
            part["items"] = json!([]);
        }
        who.push(format!("{label} {}", money(f(&p["amount"]))));
        push(state, "sales", part)?;
    }
    Ok(format!("Dividida: {}", who.join(" / ")))
}

// ---------------------------------------------------------------- historial

fn is_admin(user: Option<&Value>) -> bool {
    user.is_some_and(|u| u["role"] == "admin")
}

/// review: el administrador debe verlo. Lo que hace un administrador no se marca.
pub fn log(state: &mut Value, env: &mut Env, action: &str, description: String, actor: &Value, review: bool) -> Res<()> {
    let user = find(state, "users", actor);
    let entry = json!({
        "id": (env.uid)(), "action": action, "description": description, "user_id": actor,
        "user_name": user.map_or(json!("Sin identificar"), |u| u["full_name"].clone()), // sigue legible si se elimina al usuario
        "review": review && !is_admin(user), "metadata": {}, "created_at": iso(env.now)
    });
    push(state, "logs", entry)
}

type Field = (&'static str, &'static str, fn(&Value) -> String);

fn price(v: &Value) -> String {
    money(f(v))
}

const PRODUCT: [Field; 12] = [
    ("code", "código", text),
    ("subcategory", "subcategoría", text),
    ("description", "descripción", text),
    ("cost", "costo", price),
    ("type", "tipo", |v| ["", "normal", "compuesto", "base"][f(v).clamp(0.0, 3.0) as usize].into()),
    ("no_stock", "descuenta stock", |v| if truthy(v) { "no".into() } else { "sí".into() }),
    ("components", "productos base", |v| v.as_array().map_or(0, Vec::len).to_string()),
    ("name", "nombre", text),
    ("category", "categoría", text),
    ("price", "precio", price),
    ("stock", "stock", text),
    ("low_stock_threshold", "avisar bajo", text),
];
const TABLE: [Field; 4] = [
    ("name", "nombre", text),
    ("hourly_rate", "tarifa", price),
    ("color", "paño", text),
    ("ball_icon", "bola", text),
];
const USER: [Field; 5] = [
    ("full_name", "nombre", text),
    ("username", "usuario", text),
    ("role", "rol", text),
    ("active", "estado", |v| if truthy(v) { "activo".into() } else { "inactivo".into() }),
    ("password", "contraseña", |_| "•••".into()),
];

/// "precio $1.200 → $1.500, stock 10 → 8"; vacío si nada cambió.
fn changes(before: &Value, patch: &Value, fields: &[Field]) -> String {
    let changed = fields.iter().filter_map(|(key, label, show)| {
        let new = patch.get(key)?;
        (!same(new, &before[key])).then(|| format!("{label} {} → {}", show(&before[key]), show(new)))
    });
    changed.collect::<Vec<_>>().join(", ")
}

fn item_list(items: &[Value]) -> String {
    items
        .iter()
        .map(|l| format!("{} x{}", text(&l["name"]), text(&l["quantity"])))
        .collect::<Vec<_>>()
        .join(", ")
}

fn paused_seconds(session: &Value, at: i64) -> f64 {
    let open = if truthy(&session["paused_at"]) {
        (at as f64 - millis(&session["paused_at"])) / 1000.0
    } else {
        0.0
    };
    f(&session["paused_seconds"]) + open
}

/// Desde aquí, la pausa de una mesa cobrada se marca para revisar.
const LONG_PAUSE: f64 = 600.0;

/// Deja en el historial lo que se contó distinto del stock del sistema.
fn log_count(state: &mut Value, env: &mut Env, snapshot: &Value, when: &str, actor: &Value) -> Res<()> {
    let mut diff = vec![];
    for c in snapshot.as_array().into_iter().flatten() {
        let Some(p) = find(state, "products", &c["product_id"]) else {
            continue;
        };
        let d = f(&c["counted_stock"]) - f(&p["stock"]);
        if d != 0.0 {
            let word = if d < 0.0 { "faltan" } else { "sobran" };
            diff.push(format!(
                "{} {word} {} (sistema {}, contado {})",
                text(&p["name"]),
                text(&num(d.abs())),
                text(&p["stock"]),
                text(&c["counted_stock"])
            ));
        }
    }
    if diff.is_empty() {
        return Ok(());
    }
    log(state, env, "count_diff", format!("Conteo al {when} caja: {}", diff.join("; ")), actor, true)
}

fn track_user(state: &mut Value, actor: &Value) {
    let register = state["currentCashRegisterId"].clone();
    if let Some(i) = index(state, "cashRegisters", &register)
        && let Some(users) = state["cashRegisters"][i]["users_involved"].as_array_mut()
        && !users.contains(actor)
    {
        users.push(actor.clone());
    }
}

/// Qué se descuenta al vender: el producto, sus productos base si es compuesto, o nada.
pub fn stock_moves(product: &Value, quantity: f64) -> Vec<(Value, f64)> {
    match product["components"].as_array().filter(|c| !c.is_empty()) {
        Some(parts) => parts.iter().map(|c| (c["product_id"].clone(), quantity * f(&c["quantity"]))).collect(),
        None if truthy(&product["no_stock"]) => vec![],
        None => vec![(product["id"].clone(), quantity)],
    }
}

/// Descuenta el carrito del inventario y devuelve sus líneas; si algo no alcanza, no toca nada.
fn take_stock(state: &mut Value, cart: &Value) -> Result<Vec<Value>, Reply> {
    let (mut lines, mut left) = (vec![], Map::new()); // stock que quedará de cada producto tocado
    for c in cart.as_array().into_iter().flatten() {
        let short = |v: &Value| refuse(format!("Stock insuficiente para {}", text(v)));
        let p = find(state, "products", &c["productId"]).ok_or_else(|| short(&c["productId"]))?;
        for (id, quantity) in stock_moves(p, f(&c["quantity"])) {
            let part = find(state, "products", &id).ok_or_else(|| short(&p["name"]))?;
            let rest = f(left.get(&text(&id)).unwrap_or(&part["stock"])) - quantity;
            if rest < 0.0 {
                return Err(short(&part["name"]));
            }
            left.insert(text(&id), num(rest));
        }
        lines.push(json!({ "product_id": p["id"], "name": p["name"], "quantity": c["quantity"], "unit_price": p["price"] }));
    }
    for (id, stock) in left {
        update(state, "products", &json!(id), &json!({ "stock": stock }));
    }
    Ok(lines)
}

fn schedule_text(s: &Value) -> String {
    const DAYS: [&str; 7] = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];
    let days: Vec<_> = s["days_of_week"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| DAYS.get(d.as_u64()? as usize).copied())
        .collect();
    let sign = if s["kind"] == "surcharge" { "+" } else { "-" };
    format!(
        "{sign}{}% {} de {} a {}",
        text(&s["percent"]),
        days.join(", "),
        text(&s["start_time"]),
        text(&s["end_time"])
    )
}

fn setting_label(key: &str) -> &str {
    match key {
        "theme" => "tema",
        "sidebar" => "barra lateral",
        "motion" => "animaciones",
        "intro" => "animación de inicio",
        "primary_color" => "color de botones",
        "accent_color" => "color de detalles",
        "secondary_color" => "color de avisos",
        "interface" => "interfaz",
        "min_minutes" => "tiempo mínimo de juego",
        "ticket_width" => "ancho del papel",
        "printer_method" => "forma de imprimir",
        "printer_baud" => "velocidad de la impresora",
        "printer_cut" => "corte de papel",
        "printer_drawer" => "gaveta",
        other => other,
    }
}

fn event_label(key: &str) -> &'static str {
    match key {
        "open_cash" => "Apertura de caja",
        "close_cash" => "Cierre de caja",
        "start_table" => "Inicio de mesa",
        "pay_table" => "Pago de mesa",
        "direct_sale" => "Venta directa",
        _ => "Cambio de mesa",
    }
}

// ---------------------------------------------------------------- acciones

fn done() -> Reply {
    Reply { changed: true, body: Map::new() }
}

fn refuse(message: impl Into<String>) -> Reply {
    Reply {
        changed: false,
        body: Map::from_iter([("error".into(), Value::String(message.into()))]),
    }
}

fn with_ticket(ticket: Value) -> Reply {
    Reply {
        changed: true,
        body: Map::from_iter([("ticket".into(), ticket)]),
    }
}

fn free_table() -> Value {
    json!({ "status": "free", "started_at": null, "accumulated_seconds": 0, "current_session_id": null, "current_cash_register_id": null })
}

/// Ejecuta una acción sobre `state`. Los argumentos van en el orden del original, con quien actúa al final.
pub fn run(state: &mut Value, action: &str, args: &[Value], env: &mut Env) -> Res<Reply> {
    static NULL: Value = Value::Null;
    let arg = |i: usize| args.get(i).unwrap_or(&NULL);
    let now = json!(iso(env.now));

    match action {
        "login" => {
            let (name, typed) = (arg(0), text(arg(1)));
            let user = list(state, "users")
                .iter()
                .find(|u| u["username"] == *name && truthy(&u["active"]) && (env.verify)(&text(&u["password"]), &typed))
                .cloned();
            let Some(user) = user else {
                let target = list(state, "users").iter().find(|u| u["username"] == *name).cloned();
                let who = target.as_ref().map_or("usuario desconocido".into(), |t| text(&t["full_name"]));
                log(state, env, "login_failed", format!("Entrada rechazada: {who}"), &NULL, is_admin(target.as_ref()))?;
                let mut reply = refuse("Usuario o contraseña incorrectos");
                reply.body.shift_insert(0, "ok".into(), json!(false));
                reply.changed = true;
                return Ok(reply);
            };
            state["currentUserId"] = user["id"].clone();
            log(state, env, "login", "Entró a la app".into(), &user["id"], false)?;
            return Ok(Reply {
                changed: true,
                body: Map::from_iter([("ok".into(), json!(true))]),
            });
        }
        "logout" => {
            let actor = state["currentUserId"].clone();
            log(state, env, "logout", "Salió de la app".into(), &actor, false)?;
            state["currentUserId"] = Value::Null;
        }
        "markReviewed" => {
            let since = or(&state["reviewed_at"], &json!("")).as_str().unwrap_or("").to_owned();
            let pending = list(state, "logs")
                .iter()
                .filter(|l| truthy(&l["review"]) && l["created_at"].as_str().unwrap_or("") > since.as_str())
                .count();
            state["reviewed_at"] = now;
            log(state, env, "history_review", format!("Revisó {pending} movimientos pendientes"), arg(0), false)?;
        }
        "addNotification" => {
            let note = json!({ "id": (env.uid)(), "message": arg(0), "created_by": arg(1), "created_at": now });
            push(state, "notifications", note)?;
            log(state, env, "notification", format!("Aviso publicado: {}", text(arg(0))), arg(1), false)?;
        }

        "addUser" => {
            let p = arg(0);
            let user = json!({
                "id": (env.uid)(), "username": p["username"], "password": or(&p["password"], &json!("1234")),
                "full_name": p["full_name"], "role": p["role"], "active": true
            });
            push(state, "users", user)?;
            log(
                state,
                env,
                "user_create",
                format!("Usuario creado: {} ({})", text(&p["full_name"]), text(&p["role"])),
                arg(1),
                false,
            )?;
        }
        "updateUser" => {
            let before = need(state, "users", arg(0))?;
            let (name, what) = (text(&before["full_name"]), changes(before, arg(1), &USER));
            if !what.is_empty() {
                update(state, "users", arg(0), arg(1));
                log(state, env, "user_update", format!("Usuario editado: {name}, {what}"), arg(2), false)?;
            }
        }
        "deleteUser" => {
            let name = text(&need(state, "users", arg(0))?["full_name"]);
            remove(state, "users", arg(0));
            log(state, env, "user_delete", format!("Usuario eliminado: {name}"), arg(1), false)?;
        }

        "openCashRegister" => {
            let (p, actor) = (arg(0), arg(1));
            let user = need(state, "users", actor)?.clone();
            let register = json!({
                "id": (env.uid)(), "status": "open", "opened_at": now, "opened_by": actor,
                "initial_cash": p["initialCash"], "initial_cash_detail": p["cashDetail"], "initial_inventory_snapshot": p["inventorySnapshot"],
                "closed_at": null, "closed_by": null, "final_cash": null, "final_inventory_snapshot": null,
                "users_involved": [actor], "notes": or(&p["notes"], &json!(""))
            });
            state["currentCashRegisterId"] = register["id"].clone();
            push(state, "cashRegisters", register)?;
            log(state, env, "open_cash", format!("Apertura de caja con {}", price(&p["initialCash"])), actor, false)?;
            log_count(state, env, &p["inventorySnapshot"], "abrir", actor)?;

            let mut t = Ticket::new(state, "open_cash", event_label("open_cash"));
            t.bills(&p["cashDetail"]);
            t.pair("Efectivo inicial", &price(&p["initialCash"]));
            t.count("Inventario inicial", &p["inventorySnapshot"]);
            return Ok(with_ticket(t.finish(&now, &user)));
        }
        "closeCashRegister" => {
            let (p, actor) = (arg(0), arg(1));
            let id = state["currentCashRegisterId"].clone();
            let register = need(state, "cashRegisters", &id)?.clone();
            let user = need(state, "users", actor)?.clone();
            // Con mesas abiertas, su cobro quedaría fuera de todo turno.
            let busy: Vec<_> = list(state, "tables").iter().filter(|t| t["status"] != "free").map(|t| text(&t["name"])).collect();
            if !busy.is_empty() {
                return Ok(refuse(format!("Cobra antes de cerrar: {}", busy.join(", "))));
            }
            let (sales, cash) = (sales_of(state, &id), cash_of(state, &id));
            let mut times: Map<String, Value> = Map::new();
            for s in list(state, "sessions").iter().filter(|s| s["cash_register_id"] == id) {
                let name = find(state, "tables", &s["table_id"]).map_or("Mesa eliminada".into(), |t| text(&t["name"]));
                let total = times.get(&name).map_or(0.0, f) + f(&s["accumulated_seconds"]);
                times.insert(name, num(total));
            }
            let names: Vec<_> = register["users_involved"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|u| find(state, "users", u).map_or("Usuario desconocido".into(), |u| text(&u["full_name"])))
                .collect();

            update(
                state,
                "cashRegisters",
                &id,
                &json!({
                    "status": "closed", "closed_at": now, "closed_by": actor, "closing_notes": or(&p["notes"], &json!("")), "final_cash": p["finalCash"], "final_cash_detail": p["cashDetail"], "final_inventory_snapshot": p["inventorySnapshot"]
                }),
            );
            state["currentCashRegisterId"] = Value::Null;
            let (initial, counted) = (f(&register["initial_cash"]), f(&p["finalCash"]));
            let (expected, diff) = (initial + cash, counted - (initial + cash));
            let result = match diff {
                0.0 => ", cuadra".into(),
                d if d < 0.0 => format!(", faltan {}", money(-d)),
                d => format!(", sobran {}", money(d)),
            };
            log(
                state,
                env,
                "close_cash",
                format!("Cierre de caja: ventas {}, esperado {}, contado {}{result}", money(sales), money(expected), money(counted)),
                actor,
                diff != 0.0,
            )?;
            log_count(state, env, &p["inventorySnapshot"], "cerrar", actor)?;

            let mut t = Ticket::new(state, "close_cash", event_label("close_cash"));
            t.pair("Apertura", &date_time(&register["opened_at"]));
            t.pair("Cierre", &date_time(&now));
            t.rule('-');
            t.pair("Efectivo inicial", &money(initial));
            t.pair("Ventas del turno", &money(sales));
            if cash != sales {
                t.pair("Entró en efectivo", &money(cash));
            }
            t.pair("Efectivo esperado", &money(expected));
            t.bills(&p["cashDetail"]);
            t.pair("Efectivo contado", &money(counted));
            t.pair("Diferencia", &money(diff));
            t.rule('-');
            t.center("Tiempo por mesa");
            for (name, seconds) in &times {
                t.pair(name, &duration(f(seconds)));
            }
            t.rule('-');
            t.center("Usuarios en el turno");
            for n in &names {
                t.center(n);
            }
            t.count("Inventario final", &p["inventorySnapshot"]);
            let mut reply = with_ticket(t.finish(&now, &user));
            let times: Vec<_> = times.iter().map(|(name, seconds)| json!({ "name": name, "seconds": seconds })).collect();
            reply
                .body
                .insert("summary".into(), json!({ "totalSales": num(sales), "tableTime": times, "userNames": names }));
            return Ok(reply);
        }

        "updateTable" => {
            let before = need(state, "tables", arg(0))?;
            let (name, what) = (text(&before["name"]), changes(before, arg(1), &TABLE));
            if !what.is_empty() {
                update(state, "tables", arg(0), arg(1));
                log(state, env, "table_update", format!("Mesa editada: {name}, {what}"), arg(2), false)?;
            }
        }
        "addTable" => {
            let p = arg(0);
            let hourly = or(&p["hourly_rate"], &json!(6000)).clone();
            let mut table = json!({ "id": (env.uid)(), "name": p["name"], "color": p["color"], "ball_icon": p["ball_icon"], "hourly_rate": hourly });
            if !p["kind"].is_null() {
                table["kind"] = p["kind"].clone();
            }
            assign(&mut table, &free_table());
            table["sort_order"] = json!(list(state, "tables").len() + 1);
            push(state, "tables", table)?;
            log(
                state,
                env,
                "table_create",
                format!("Mesa creada: {}, {} / hora", text(&p["name"]), price(&hourly)),
                arg(1),
                false,
            )?;
        }
        "deleteTable" => {
            let name = text(&need(state, "tables", arg(0))?["name"]);
            remove(state, "tables", arg(0));
            log(state, env, "table_delete", format!("Mesa eliminada: {name}"), arg(1), true)?;
        }
        "startTable" => {
            let (id, actor) = (arg(0), arg(1));
            let register = state["currentCashRegisterId"].clone();
            if !truthy(&register) {
                return Ok(refuse("Debes abrir caja antes de iniciar una mesa"));
            }
            let table = need(state, "tables", id)?.clone();
            let user = need(state, "users", actor)?.clone();
            let session = json!({
                "id": (env.uid)(), "table_id": id, "cash_register_id": register, "started_at": now, "ended_at": null, "started_by": actor, "ended_by": null,
                "accumulated_seconds": 0, "rate_applied": null, "schedule_adjustment_pct": 0,
                "time_total": 0, "items_total": 0, "grand_total": 0, "items": [], "migration_history": [], "status": "open"
            });
            update(
                state,
                "tables",
                id,
                &json!({
                    "status": "active", "started_at": now, "accumulated_seconds": 0, "current_session_id": session["id"], "current_cash_register_id": register
                }),
            );
            push(state, "sessions", session)?;
            track_user(state, actor);
            log(state, env, "start_table", format!("Mesa iniciada: {}", text(&table["name"])), actor, false)?;

            let mut t = Ticket::new(state, "start_table", event_label("start_table"));
            t.pair("Mesa", &text(&table["name"]));
            t.pair("Hora de inicio", &clock_time(&local(env.now)));
            t.pair("Tarifa hora", &price(&table["hourly_rate"]));
            return Ok(with_ticket(t.finish(&now, &user)));
        }
        "pauseTable" => {
            let table = need(state, "tables", arg(0))?.clone();
            if table["status"] == "active" {
                let seconds = elapsed(&table, env.now);
                let parts = segments(state, &table, env.now);
                update(
                    state,
                    "tables",
                    arg(0),
                    &json!({ "status": "paused", "started_at": null, "accumulated_seconds": num(seconds) }),
                );
                update(
                    state,
                    "sessions",
                    &table["current_session_id"],
                    &json!({ "accumulated_seconds": num(seconds), "segments": parts, "paused_at": now }),
                );
                log(
                    state,
                    env,
                    "pause_table",
                    format!("Mesa pausada: {}, con {} de juego", text(&table["name"]), duration(seconds)),
                    arg(1),
                    false,
                )?;
            }
        }
        "resumeTable" => {
            let table = need(state, "tables", arg(0))?.clone();
            if table["status"] == "paused" {
                let session = need(state, "sessions", &table["current_session_id"])?;
                let stopped = paused_seconds(session, env.now);
                let last = stopped - f(&session["paused_seconds"]);
                update(state, "tables", arg(0), &json!({ "status": "active", "started_at": now }));
                update(
                    state,
                    "sessions",
                    &table["current_session_id"],
                    &json!({ "paused_seconds": num(stopped), "paused_at": null }),
                );
                log(
                    state,
                    env,
                    "resume_table",
                    format!("Mesa reanudada: {}, estuvo {} en pausa", text(&table["name"]), duration(last)),
                    arg(1),
                    false,
                )?;
            }
        }
        "sellToTable" => {
            let table = need(state, "tables", arg(0))?.clone();
            if !truthy(&table["current_session_id"]) {
                return Ok(refuse("La mesa no tiene una sesión activa"));
            }
            let lines = match take_stock(state, arg(1)) {
                Ok(lines) => lines,
                Err(reply) => return Ok(reply),
            };
            if let Some(i) = index(state, "sessions", &table["current_session_id"]) {
                let mut items = state["sessions"][i]["items"].as_array().cloned().unwrap_or_default();
                items.extend(lines.iter().cloned());
                state["sessions"][i]["items"] = Value::Array(items);
            }
            track_user(state, arg(2));
            log(
                state,
                env,
                "sell_to_table",
                format!("Venta a {}: {}{}", text(&table["name"]), item_list(&lines), if truthy(arg(3)) { format!(". Obs.: {}", text(arg(3))) } else { String::new() }),
                arg(2),
                false,
            )?;
        }
        "migrateTable" => {
            let (Some(from), Some(to)) = (find(state, "tables", arg(0)).cloned(), find(state, "tables", arg(1)).cloned()) else {
                return Ok(refuse("Mesa no encontrada"));
            };
            if to["status"] != "free" {
                return Ok(refuse("La mesa de destino no está libre"));
            }
            if from["status"] == "free" {
                return Ok(refuse("La mesa de origen no está en uso"));
            }
            let user = need(state, "users", arg(2))?.clone();
            let session = need(state, "sessions", &from["current_session_id"])?;
            let mut moves = session["migration_history"].as_array().cloned().unwrap_or_default();
            moves.push(json!({ "from_table_id": arg(0), "to_table_id": arg(1), "at": now }));
            let bill = table_bill(state, &from, env.now)?;
            let parts = segments(state, &from, env.now); // lo jugado aquí conserva la tarifa de esta mesa
            update(state, "tables", arg(0), &free_table());
            update(
                state,
                "tables",
                arg(1),
                &json!({
                    "status": from["status"], "started_at": if from["status"] == "active" { now.clone() } else { Value::Null },
                    "accumulated_seconds": bill["seconds"], "current_session_id": from["current_session_id"], "current_cash_register_id": from["current_cash_register_id"]
                }),
            );
            update(
                state,
                "sessions",
                &from["current_session_id"],
                &json!({
                    "table_id": arg(1), "accumulated_seconds": bill["seconds"], "segments": parts, "migration_history": moves
                }),
            );
            track_user(state, arg(2));
            let (a, b) = (text(&from["name"]), text(&to["name"]));
            log(state, env, "migrate_table", format!("Migración: {a} -> {b}"), arg(2), false)?;

            let mut t = Ticket::new(state, "migrate_table", event_label("migrate_table"));
            t.center(&format!("{a}  ->  {b}"));
            t.pair("Hora", &clock_time(&local(env.now)));
            t.pair("Saldo acumulado", &price(&bill["grandTotal"]));
            return Ok(with_ticket(t.finish(&now, &user)));
        }
        "payTable" => {
            let (id, actor) = (arg(0), arg(1));
            let table = need(state, "tables", id)?.clone();
            if table["status"] == "free" {
                return Ok(refuse("La mesa ya está libre"));
            }
            let user = need(state, "users", actor)?.clone();
            let at = if truthy(arg(2)) { f(arg(2)) as i64 } else { env.now };
            let bill = table_bill(state, &table, at)?;
            let paid = payment(state, f(&bill["grandTotal"]), arg(3))?;
            let session = &table["current_session_id"];
            let stopped = paused_seconds(need(state, "sessions", session)?, env.now);
            update(
                state,
                "sessions",
                session,
                &json!({
                    "paused_seconds": num(stopped), "paused_at": null, "ended_at": now, "ended_by": actor,
                    "accumulated_seconds": bill["seconds"], "segments": bill["segments"], "rate_applied": bill["effectiveRate"], "schedule_adjustment_pct": bill["adjustmentPct"],
                    "time_total": bill["timeTotal"], "items_total": bill["itemsTotal"], "grand_total": bill["grandTotal"], "status": "paid"
                }),
            );
            let sale = json!({
                "id": (env.uid)(), "kind": "table", "table_id": id, "session_id": session, "cash_register_id": state["currentCashRegisterId"],
                "total": bill["grandTotal"], "created_by": actor, "created_at": now, "items": bill["items"]
            });
            let who = record_sale(state, env, sale, &paid, &text(&table["name"]))?;
            update(state, "tables", id, &free_table());
            track_user(state, actor);
            let played = duration(f(&bill["seconds"]));
            let pause = if stopped >= 1.0 { format!(" y {} en pausa", duration(stopped)) } else { String::new() };
            log(
                state,
                env,
                "pay_table",
                format!("Mesa pagada: {}, {}, {played} de juego{pause}{}{who}", text(&table["name"]), price(&bill["grandTotal"]), if who.is_empty() { "" } else { ". " }),
                actor,
                stopped >= LONG_PAUSE || !who.is_empty(),
            )?;

            let mut t = Ticket::new(state, "pay_table", event_label("pay_table"));
            t.pair("Mesa", &text(&table["name"]));
            t.pair("Tiempo jugado", &played);
            for s in bill["segments"].as_array().into_iter().flatten() {
                let pct = f(&s["pct"]);
                let pct = if pct == 0.0 {
                    String::new()
                } else {
                    format!(" {}{}%", if pct > 0.0 { "+" } else { "" }, text(&num(pct)))
                };
                t.pair(&format!("{} a {}{pct}", duration(f(&s["seconds"])), price(&s["rate"])), &price(&s["total"]));
            }
            t.pair("Subtotal tiempo", &price(&bill["timeTotal"]));
            if let Some(items) = bill["items"].as_array().filter(|i| !i.is_empty()) {
                t.rule('-');
                t.center("Consumo");
                t.items(items);
                t.pair("Subtotal consumo", &price(&bill["itemsTotal"]));
            }
            t.rule('=');
            t.pair("TOTAL", &price(&bill["grandTotal"]));
            if !who.is_empty() {
                t.center(&who);
            }
            return Ok(with_ticket(t.finish(&now, &user)));
        }
        "directSale" => {
            let actor = arg(1);
            if !truthy(&state["currentCashRegisterId"]) {
                return Ok(refuse("Debes abrir caja antes de vender"));
            }
            let user = need(state, "users", actor)?.clone();
            // El pago se revisa antes de tocar el inventario.
            let due = arg(0).as_array().into_iter().flatten().fold(0.0, |sum, c| sum + f(&c["quantity"]) * find(state, "products", &c["productId"]).map_or(0.0, |p| f(&p["price"])));
            let paid = payment(state, due, arg(2))?;
            let lines = match take_stock(state, arg(0)) {
                Ok(lines) => lines,
                Err(reply) => return Ok(reply),
            };
            let total = lines.iter().fold(0.0, |sum, l| sum + f(&l["quantity"]) * f(&l["unit_price"]));
            let sale = json!({
                "id": (env.uid)(), "kind": "direct", "table_id": null, "session_id": null, "cash_register_id": state["currentCashRegisterId"],
                "total": num(total), "created_by": actor, "created_at": now, "items": lines
            });
            let who = record_sale(state, env, sale, &paid, "Venta directa")?;
            track_user(state, actor);
            log(state, env, "direct_sale", format!("Venta directa: {}, {}{}{who}", item_list(&lines), money(total), if who.is_empty() { "" } else { ". " }), actor, !who.is_empty())?;

            let mut t = Ticket::new(state, "direct_sale", event_label("direct_sale"));
            t.items(&lines);
            t.rule('=');
            t.pair("TOTAL", &money(total));
            if !who.is_empty() {
                t.center(&who);
            }
            return Ok(with_ticket(t.finish(&now, &user)));
        }

        "addProduct" => {
            let p = arg(0);
            let mut product = json!({
                "id": (env.uid)(), "name": p["name"], "category": or(&p["category"], &json!("general")), "price": p["price"], "stock": p["stock"],
                "low_stock_threshold": or(&p["low_stock_threshold"], &json!(15))
            });
            for key in ["code", "subcategory", "description", "cost", "type", "no_stock", "components"] {
                if !p[key].is_null() {
                    product[key] = p[key].clone();
                }
            }
            push(state, "products", product)?;
            log(
                state,
                env,
                "product_create",
                format!("Producto creado: {}, {}, stock {}", text(&p["name"]), price(&p["price"]), text(&p["stock"])),
                arg(1),
                false,
            )?;
        }
        // Única vía de un empleado para tocar el stock: exige motivo y queda por revisar.
        "adjustStock" => {
            let (delta, reason, actor) = (f(arg(1)), arg(2), arg(3));
            let product = need(state, "products", arg(0))?;
            let (name, before) = (text(&product["name"]), text(&product["stock"]));
            let stock = f(&product["stock"]) + delta;
            if delta == 0.0 || !truthy(reason) {
                return Ok(refuse("Falta la cantidad o el motivo"));
            }
            if stock < 0.0 {
                return Ok(refuse(format!("Solo quedan {before} de {name}")));
            }
            update(state, "products", arg(0), &json!({ "stock": num(stock) }));
            track_user(state, actor);
            let verb = if delta < 0.0 { "quitó" } else { "agregó" };
            log(
                state,
                env,
                "stock_adjust",
                format!("{name}: {verb} {} ({before} → {}). Motivo: {}", text(&num(delta.abs())), text(&num(stock)), text(reason)),
                actor,
                true,
            )?;
        }
        "updateProduct" => {
            let before = need(state, "products", arg(0))?;
            let (name, what) = (text(&before["name"]), changes(before, arg(1), &PRODUCT));
            if !what.is_empty() {
                update(state, "products", arg(0), arg(1));
                log(state, env, "product_update", format!("Producto editado: {name}, {what}"), arg(2), false)?;
            }
        }
        "deleteProduct" => {
            let p = need(state, "products", arg(0))?;
            let what = format!("Producto eliminado: {}, con stock {}", text(&p["name"]), text(&p["stock"]));
            remove(state, "products", arg(0));
            log(state, env, "product_delete", what, arg(1), false)?;
        }

        "addReservation" => {
            let p = arg(0);
            let reservation = json!({
                "id": (env.uid)(), "table_id": p["table_id"], "customer_name": p["customer_name"], "reservation_date": p["reservation_date"],
                "start_time": p["start_time"], "end_time": p["end_time"], "notes": or(&p["notes"], &json!("")), "created_by": arg(1), "created_at": now
            });
            push(state, "reservations", reservation)?;
            log(
                state,
                env,
                "reservation_create",
                format!(
                    "Reserva creada para {}, {} a las {}",
                    text(&p["customer_name"]),
                    text(&p["reservation_date"]),
                    text(&p["start_time"])
                ),
                arg(1),
                false,
            )?;
        }
        "deleteReservation" => {
            let name = text(&need(state, "reservations", arg(0))?["customer_name"]);
            remove(state, "reservations", arg(0));
            log(state, env, "reservation_delete", format!("Reserva eliminada: {name}"), arg(1), false)?;
        }
        "addSchedule" => {
            let p = arg(0);
            let schedule = json!({
                "id": (env.uid)(), "scope": if truthy(&p["table_id"]) { "table" } else { "global" }, "table_id": or(&p["table_id"], &NULL),
                "days_of_week": p["days_of_week"], "start_time": p["start_time"], "end_time": p["end_time"], "kind": p["kind"], "percent": p["percent"], "active": true
            });
            let what = schedule_text(&schedule);
            push(state, "schedules", schedule)?;
            log(state, env, "schedule_create", format!("Horario creado: {what}"), arg(1), false)?;
        }
        "deleteSchedule" => {
            let what = schedule_text(need(state, "schedules", arg(0))?);
            remove(state, "schedules", arg(0));
            log(state, env, "schedule_delete", format!("Horario eliminado: {what}"), arg(1), false)?;
        }

        "updatePrintSetting" => {
            let (key, mode) = (text(arg(0)), text(arg(1)));
            state["printSettings"][&key] = arg(1).clone();
            let mode = match mode.as_str() {
                "ask" => "preguntar",
                "auto" => "automática",
                _ => "no imprimir",
            };
            log(state, env, "print_setting_update", format!("Impresión {}: {mode}", event_label(&key)), arg(2), false)?;
        }
        "setRateMode" => {
            state["appSettings"]["rate_mode"] = arg(0).clone();
            let label = if arg(0) == "current" { "todo a la tarifa del cobro" } else { "cada tramo a su tarifa" };
            log(state, env, "rate_mode_update", format!("Cobro al cambiar de horario: {label}"), arg(1), false)?;
        }
        "updateAppSettings" => {
            let keys: Vec<_> = arg(0).as_object().into_iter().flatten().map(|(k, _)| setting_label(k)).collect();
            let what = format!("Ajuste cambiado: {}", keys.join(", "));
            assign(&mut state["appSettings"], arg(0));
            let last = list(state, "logs")
                .last()
                .filter(|l| l["description"] == what && l["user_id"] == *arg(1))
                .map(|l| l["id"].clone());
            log(state, env, "app_settings_update", what, arg(1), false)?;
            // Arrastrar el selector de color dispara decenas de cambios: se deja uno.
            if let (Some(id), Some(logs)) = (last, state["logs"].as_array_mut()) {
                logs.remove(logs.len() - 2);
                if let Some(l) = logs.last_mut() {
                    l["id"] = id;
                }
            }
        }
        "setClientMode" => state["clientMode"] = arg(0).clone(),
        _ => return Err("TypeError: nucleo(...).actions[action] is not a function".into()), // texto del original
    }
    Ok(done())
}
