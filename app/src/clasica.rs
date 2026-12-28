//! Lo que hacía la app anterior del salón y la nueva no tenía: clientes que quedan debiendo, meseros,
//! retiros de caja, categorías y anulaciones. La interfaz clásica lo usa; los datos son los mismos.

use crate::Res;
use crate::logica::{Env, Reply, cash_of, f, find, iso, list, log, money, num, push, stock_moves, text, update};
use serde_json::{Map, Value, json};

pub const ACTIONS: [&str; 14] = [
    "addCashMove", "setMachines", "payMachines", "setMachineFavorite", "addClient", "updateClient", "addWaiter", "updateWaiter", "addCategory", "updateCategory", "deleteCategory", "payDebt", "voidSale", "setSurcharge",
];
/// Las que la app anterior también le mostraba a un empleado.
pub const EMPLOYEE: [&str; 6] = ["addCashMove", "payDebt", "setMachines", "payMachines", "setMachineFavorite", "addClient"];

fn field(v: &Value, max: usize) -> Res<String> {
    let s = v.as_str().unwrap_or_default().trim();
    if s.chars().count() > max { Err(format!("Un texto pasa de {max} letras")) } else { Ok(s.into()) }
}

fn required(v: &Value, what: &str) -> Res<String> {
    field(v, 80).and_then(|s| if s.is_empty() { Err(format!("Falta {what}")) } else { Ok(s) })
}

/// Dígito verificador de un RUT.
pub fn rut_digit(rut: &str) -> char {
    let sum: u32 = rut.bytes().rev().zip([2, 3, 4, 5, 6, 7].iter().cycle()).map(|(d, m)| u32::from(d - b'0') * m).sum();
    match 11 - sum % 11 {
        11 => '0',
        10 => 'K',
        n => char::from_digit(n, 10).unwrap_or('0'),
    }
}

fn client(state: &Value, p: &Value, id: &Value) -> Res<Value> {
    let rut = field(&p["rut"], 9)?;
    if !rut.is_empty() {
        if rut.len() < 6 || !rut.bytes().all(|b| b.is_ascii_digit()) {
            return Err("El RUT debe tener por lo menos 6 dígitos".into());
        }
        if list(state, "clients").iter().any(|c| c["id"] != *id && c["rut"] == json!(rut)) {
            return Err("El Rut ya se Encuentra ingresado !".into());
        }
    }
    let dv = if rut.is_empty() { String::new() } else { rut_digit(&rut).into() };
    Ok(json!({
        "rut": rut, "dv": dv, "name": required(&p["name"], "el nombre del cliente")?, "nick": field(&p["nick"], 80)?,
        "phone": field(&p["phone"], 30)?, "email": field(&p["email"], 120)?, "notes": field(&p["notes"], 300)?
    }))
}

fn open_register(state: &Value) -> Res<Value> {
    Some(state["currentCashRegisterId"].clone()).filter(|r| !r.is_null()).ok_or_else(|| "Apertura de Caja NO REALIZADA".into())
}

/// Una categoría, o subcategoría si trae `parent`, no se repite dentro del mismo grupo.
fn category(state: &Value, name: &Value, parent: &Value, id: &Value) -> Res<String> {
    let name = required(name, "el nombre")?.to_uppercase();
    if list(state, "categories").iter().any(|c| c["id"] != *id && c["parent"] == *parent && text(&c["name"]).to_uppercase() == name) {
        return Err("Categoría ya existe".into());
    }
    Ok(name)
}

/// Productos de una categoría o subcategoría.
fn members(state: &Value, c: &Value) -> Vec<Value> {
    let parent = find(state, "categories", &c["parent"]).map(|p| &p["name"]);
    let inside = |p: &&Value| match parent {
        Some(top) => p["category"] == *top && p["subcategory"] == c["name"],
        None => p["category"] == c["name"],
    };
    list(state, "products").iter().filter(inside).map(|p| p["id"].clone()).collect()
}

pub fn run(state: &mut Value, action: &str, args: &[Value], env: &mut Env) -> Res<Reply> {
    let arg = |i: usize| args.get(i).unwrap_or(&Value::Null);
    let actor = args.last().cloned().unwrap_or_default();
    let now = json!(iso(env.now));
    let missing = || "Eso ya no existe. Vuelve a intentarlo".to_owned();
    let mut body = Map::new();

    let (what, review) = match action {
        "addCashMove" => {
            let register = open_register(state)?;
            let (kind, note) = (text(arg(0)), field(arg(2), 300)?);
            let amount = arg(1).as_i64().filter(|n| (1..=100_000_000).contains(n)).ok_or("Debe Ingresar un Monto Mayor a Cero")?;
            if kind != "in" && kind != "out" {
                return Err("Debe Seleccionar el Tipo de Movimiento (Ingreso - Retiro)".into());
            }
            let entry = find(state, "cashRegisters", &register).ok_or_else(missing)?;
            if note.is_empty() {
                return Err("Escribe el motivo".into());
            }
            let before = f(&entry["initial_cash"]) + cash_of(state, &register);
            let after = before + if kind == "in" { amount as f64 } else { -(amount as f64) };
            if after < 0.0 {
                return Err(format!("No alcanza: en la caja hay {}", money(before)));
            }
            let mut moves = entry["moves"].as_array().cloned().unwrap_or_default();
            moves.push(json!({ "kind": kind, "amount": amount, "note": note, "by": actor, "at": now }));
            update(state, "cashRegisters", &register, &json!({ "moves": moves }));
            let label = if kind == "in" { "Ingreso" } else { "Retiro" };
            (format!("{label} de efectivo: {}. Caja de {} a {}. Motivo: {note}", money(amount as f64), money(before), money(after)), true)
        }
        "setMachines" => {
            let (kind, note) = (text(arg(0)), field(arg(2), 300)?);
            let amount = arg(1).as_i64().filter(|n| (0..=1_000_000_000).contains(n)).ok_or("Hay una cantidad que no es válida")?;
            let before = f(&state["machinesCash"]) as i64;
            let after = match kind.as_str() {
                "set" => amount,
                "in" => before + amount,
                "out" => before - amount,
                _ => return Err("Elige el tipo de cambio".into()),
            };
            if !(0..=1_000_000_000).contains(&after) {
                return Err(format!("No alcanza o es demasiado: para máquinas hay {}", money(before as f64)));
            }
            state["machinesCash"] = json!(after);
            let why = if note.is_empty() { String::new() } else { format!(". Nota: {note}") };
            (format!("Máquinas: de {} a {}{why}", money(before as f64), money(after as f64)), true)
        }
        // Retiro de máquinas a nombre de un cliente; si es nuevo, queda creado.
        "payMachines" => {
            let note = required(arg(2), "el motivo")?;
            let amount = arg(1).as_i64().filter(|n| (1..=1_000_000_000).contains(n)).ok_or("El monto debe ser mayor que cero")?;
            let before = f(&state["machinesCash"]) as i64;
            if amount > before {
                return Err(format!("No alcanza: para máquinas hay {}", money(before as f64)));
            }
            let id = if arg(0).is_object() {
                let wanted = required(&arg(0)["name"], "el nombre del cliente")?;
                match list(state, "clients").iter().find(|c| text(&c["name"]).to_lowercase() == wanted.to_lowercase()) {
                    Some(c) => c["id"].clone(),
                    None => {
                        let mut c = client(state, arg(0), &Value::Null)?;
                        let id = json!((env.uid)());
                        c["id"] = id.clone();
                        c["favorite_machines"] = json!(false);
                        push(state, "clients", c)?;
                        id
                    }
                }
            } else {
                arg(0).clone()
            };
            let name = text(&find(state, "clients", &id).ok_or_else(missing)?["name"]);
            let after = before - amount;
            state["machinesCash"] = json!(after);
            let payout = (env.uid)();
            push(state, "machinePayouts", json!({ "id": payout, "client_id": id, "client_name": name, "amount": amount, "before": before, "after": after, "reason": note, "by": actor, "at": now }))?;
            (format!("Pago de máquinas a {name} [{}]: {}. De {} a {}. Motivo: {note}", text(&id), money(amount as f64), money(before as f64), money(after as f64)), true)
        }
        "setMachineFavorite" => {
            let name = text(&find(state, "clients", arg(0)).ok_or_else(missing)?["name"]);
            let on = arg(1).as_bool().ok_or("Datos incompletos")?;
            update(state, "clients", arg(0), &json!({ "favorite_machines": on }));
            (format!("{name} {} favoritos de máquinas", if on { "entra a" } else { "sale de" }), false)
        }
        "addClient" => {
            let mut c = client(state, arg(0), &Value::Null)?;
            c["id"] = json!((env.uid)());
            c["favorite_machines"] = json!(false);
            let name = text(&c["name"]);
            push(state, "clients", c)?;
            (format!("Cliente creado: {name}"), false)
        }
        "updateClient" => {
            find(state, "clients", arg(0)).ok_or_else(missing)?;
            let c = client(state, arg(1), arg(0))?;
            update(state, "clients", arg(0), &c);
            (format!("Cliente editado: {}", text(&c["name"])), false)
        }
        "addWaiter" => {
            let name = required(arg(0), "el nombre del mesero")?.to_uppercase();
            let id = (env.uid)();
            push(state, "waiters", json!({ "id": id, "name": name }))?;
            (format!("Mesero creado: {name}"), false)
        }
        "updateWaiter" => {
            let before = text(&find(state, "waiters", arg(0)).ok_or_else(missing)?["name"]);
            let name = required(arg(1), "el nombre del mesero")?.to_uppercase();
            update(state, "waiters", arg(0), &json!({ "name": name }));
            (format!("Mesero editado: {before} → {name}"), false)
        }
        "addCategory" => {
            if !arg(1).is_null() {
                find(state, "categories", arg(1)).filter(|c| c["parent"].is_null()).ok_or_else(missing)?;
            }
            let name = category(state, arg(0), arg(1), &Value::Null)?;
            let id = (env.uid)();
            push(state, "categories", json!({ "id": id, "name": name, "parent": arg(1) }))?;
            (format!("Categoría creada: {name}"), false)
        }
        "updateCategory" => {
            let before = find(state, "categories", arg(0)).ok_or_else(missing)?.clone();
            let name = category(state, arg(1), &before["parent"], arg(0))?;
            let key = if before["parent"].is_null() { "category" } else { "subcategory" };
            for id in members(state, &before) {
                update(state, "products", &id, &json!({ key: name }));
            }
            update(state, "categories", arg(0), &json!({ "name": name }));
            (format!("Categoría editada: {} → {name}", text(&before["name"])), false)
        }
        "deleteCategory" => {
            let c = find(state, "categories", arg(0)).ok_or_else(missing)?.clone();
            if !members(state, &c).is_empty() {
                return Err("Tiene uno o más productos asociados. Primero debe cambiarlos de categoría".into());
            }
            if list(state, "categories").iter().any(|s| s["parent"] == c["id"]) {
                return Err("La Categoría tiene una o más subcategorías asociadas. Primero debe eliminarlas".into());
            }
            if let Some(l) = state["categories"].as_array_mut() {
                l.retain(|s| s["id"] != c["id"]);
            }
            (format!("Categoría eliminada: {}", text(&c["name"])), false)
        }
        // La deuda se salda entera: entra a la caja de hoy, no a la del día en que se vendió.
        "payDebt" => {
            let register = open_register(state)?;
            let method = text(arg(1));
            if !["cash", "debit", "credit", "transfer"].contains(&method.as_str()) {
                return Err("Debe seleccionar alguna forma de pago".into());
            }
            let name = text(&find(state, "clients", arg(0)).ok_or_else(missing)?["name"]);
            let debts: Vec<Value> = list(state, "sales").iter().filter(|s| s["client_id"] == *arg(0) && s["status"] == "open" && (arg(2).is_null() || s["id"] == *arg(2))).cloned().collect();
            if debts.is_empty() {
                return Err("El Cliente no Tiene Ticket Pendientes".into());
            }
            let mut total = 0.0;
            for s in &debts {
                let due = f(&s["total"]) + f(&s["tip"]);
                let mut payments = json!({ "cash": 0, "debit": 0, "credit": 0, "transfer": 0 });
                payments[&method] = num(due);
                total += due;
                update(state, "sales", &s["id"], &json!({ "status": "paid", "payments": payments, "paid_at": now, "paid_by": actor, "paid_register_id": register }));
            }
            (format!("Deuda pagada: {name}, {}", money(total)), false)
        }
        // Las ventas no se borran: se agrega la contraria, y el stock vuelve.
        "voidSale" => {
            let register = open_register(state)?;
            let sale = find(state, "sales", arg(0)).ok_or("El ticket Ingresado no Existe !")?.clone();
            if sale["kind"] == "void" || list(state, "sales").iter().any(|s| s["void_of"] == sale["id"]) {
                return Err("Esa venta ya está anulada".into());
            }
            // Una venta dividida se anula entera.
            let group: Vec<Value> = list(state, "sales").iter().filter(|s| s["id"] == sale["id"] || !sale["group"].is_null() && s["group"] == sale["group"] && s["kind"] != "void").cloned().collect();
            for sale in &group {
                let items = sale["items"].as_array().cloned().unwrap_or_default();
                for l in &items {
                    let moves = find(state, "products", &l["product_id"]).map(|p| stock_moves(p, f(&l["quantity"]))).unwrap_or_default();
                    for (id, quantity) in moves {
                        if let Some(p) = find(state, "products", &id) {
                            let stock = num(f(&p["stock"]) + quantity);
                            update(state, "products", &id, &json!({ "stock": stock }));
                        }
                    }
                }
                let mut payments = if sale["payments"].is_null() { json!({ "cash": sale["total"] }) } else { sale["payments"].clone() };
                for p in payments.as_object_mut().into_iter().flatten() {
                    *p.1 = num(-f(p.1));
                }
                if sale["status"] == "open" {
                    update(state, "sales", &sale["id"], &json!({ "status": "void" }));
                }
                let items: Vec<Value> = items.iter().map(|l| json!({ "product_id": l["product_id"], "name": l["name"], "quantity": num(-f(&l["quantity"])), "unit_price": l["unit_price"] })).collect();
                let id = (env.uid)();
                push(state, "sales", json!({
                    "id": id, "kind": "void", "void_of": sale["id"], "table_id": sale["table_id"], "session_id": null, "cash_register_id": register, "total": num(-f(&sale["total"])),
                    "tip": num(-f(&sale["tip"])), "waiter_id": sale["waiter_id"], "payments": payments, "created_by": actor, "created_at": now, "items": items
                }))?;
            }
            (format!("Venta anulada: {} del {}", money(group.iter().fold(0.0, |sum, s| sum + f(&s["total"]))), text(&sale["created_at"]).get(..10).unwrap_or_default()), true)
        }
        // La app anterior tenía un solo recargo por horario, igual todos los días y para todas las mesas.
        "setSurcharge" => {
            let time = |v: &Value| v.as_str().filter(|s| s.len() == 5 && chrono::NaiveTime::parse_from_str(s, "%H:%M").is_ok()).map(str::to_owned).ok_or("Esa hora no es válida");
            let (start, end) = (time(arg(0))?, time(arg(1))?);
            let percent = arg(2).as_i64().filter(|n| (1..=500).contains(n)).ok_or("Mínimo de ingreso para ingreso es 1 !")?;
            if start == end {
                return Err("La hora de inicio y la de fin son iguales".into());
            }
            state["schedules"].as_array_mut().ok_or_else(missing)?.retain(|s| s["classic"] != true);
            let id = (env.uid)();
            push(state, "schedules", json!({ "id": id, "classic": true, "scope": "global", "table_id": null, "days_of_week": [0, 1, 2, 3, 4, 5, 6], "start_time": start, "end_time": end, "kind": "surcharge", "percent": percent, "active": true }))?;
            (format!("Recargo por horario: +{percent}% de {start} a {end}, todos los días"), false)
        }
        _ => return Err("Acción desconocida".into()),
    };
    body.insert("ok".into(), json!(true));
    let kind = match action { "addCashMove" => "cash_move", "setMachines" => "machines_update", "payMachines" => "machines_payout", "payDebt" => "debt_paid", "voidSale" => "sale_void", "setSurcharge" => "schedule_create", _ => "classic_edit" };
    log(state, env, kind, what, &actor, review)?;
    Ok(Reply { changed: true, body })
}

/// Listas que las versiones anteriores no tenían, y código para los productos que no traen.
pub fn complete(state: &mut Value, uid: &mut dyn FnMut() -> String) {
    if state["machinesCash"].is_null() {
        state["machinesCash"] = json!(0);
    }
    for l in ["clients", "waiters", "categories", "machinePayouts"] {
        if state[l].is_null() {
            state[l] = json!([]);
        }
    }
    for i in 0..list(state, "clients").len() {
        if state["clients"][i]["favorite_machines"].is_null() {
            state["clients"][i]["favorite_machines"] = json!(false);
        }
    }
    for i in 0..list(state, "products").len() {
        if state["products"][i]["code"].is_null() {
            state["products"][i]["code"] = json!(next_code(state));
        }
        let name = state["products"][i]["category"].clone();
        if name.is_string() && !list(state, "categories").iter().any(|c| c["parent"].is_null() && c["name"] == name) {
            let c = json!({ "id": uid(), "name": name, "parent": null });
            let _ = push(state, "categories", c); // la lista existe: se creó arriba
        }
    }
}

/// Códigos C00000 a C99999, reservados como en la app anterior para los productos sin código de barras.
pub fn next_code(state: &Value) -> String {
    let used = |code: &str| list(state, "products").iter().any(|p| p["code"] == code);
    (1..).map(|n| format!("C{n:05}")).find(|c| !used(c)).unwrap_or_default()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::logica;

    fn act(state: &mut Value, name: &str, args: Value) -> Res<Reply> {
        let mut n = list(state, "logs").len() * 100;
        let mut uid = || { n += 1; format!("n{n}") };
        let mut env = Env { now: 1_700_000_000_000, uid: &mut uid, verify: &|a, b| a == b };
        let mut args = args.as_array().cloned().unwrap_or_default();
        if ACTIONS.contains(&name) { args.push(json!("u")); run(state, name, &args, &mut env) } else { logica::run(state, name, &args, &mut env) }
    }

    fn salon() -> Value {
        json!({
            "users": [{ "id": "u", "full_name": "Ana", "role": "empleado", "active": true }], "tables": [], "sessions": [], "sales": [], "logs": [], "schedules": [], "categories": [], "appSettings": {},
            "clients": [{ "id": "c", "name": "Beto" }], "waiters": [], "currentCashRegisterId": "r", "cashRegisters": [{ "id": "r", "status": "open", "initial_cash": 10000, "users_involved": [] }],
            "products": [{ "id": "pan", "name": "Pan", "price": 100, "stock": 10 }, { "id": "te", "name": "Té", "price": 500, "stock": 0, "no_stock": true },
                         { "id": "combo", "name": "Combo", "price": 1000, "stock": 0, "components": [{ "product_id": "pan", "quantity": 2 }] }]
        })
    }

    #[test]
    fn el_efectivo_cuadra_con_cada_medio_de_pago() {
        let mut s = salon();
        let cart = json!([{ "productId": "combo", "quantity": 2 }, { "productId": "te", "quantity": 1 }]); // 2.500
        assert!(act(&mut s, "directSale", json!([cart, "u", { "payments": { "cash": 2000 }, "tip": 0 }])).is_err());
        assert_eq!(s["products"][0]["stock"], 10, "un pago mal sumado no toca el inventario");
        act(&mut s, "directSale", json!([cart, "u", { "payments": { "cash": 1000, "debit": 1700 }, "tip": 200 }])).unwrap();
        assert_eq!(s["products"][0]["stock"], 6);
        assert_eq!(cash_of(&s, &json!("r")), 1000.0);
        act(&mut s, "directSale", json!([cart, "u", { "client_id": "c" }])).unwrap(); // fiada
        assert_eq!(cash_of(&s, &json!("r")), 1000.0);
        act(&mut s, "payDebt", json!(["c", "cash", null])).unwrap();
        assert!(act(&mut s, "payDebt", json!(["c", "cash", null])).is_err());
        act(&mut s, "addCashMove", json!(["out", 500, "HIELO"])).unwrap();
        assert!(act(&mut s, "addCashMove", json!(["in", 100, "  "])).is_err(), "sin motivo no entra");
        assert!(act(&mut s, "addCashMove", json!(["out", 1_000_000, "x"])).is_err(), "la caja no queda negativa");
        act(&mut s, "addCashMove", json!(["in", 100, "SENCILLO"])).unwrap();
        assert_eq!(cash_of(&s, &json!("r")), 3100.0);
        let first = s["sales"][0]["id"].clone();
        act(&mut s, "voidSale", json!([first])).unwrap();
        assert!(act(&mut s, "voidSale", json!([first])).is_err());
        assert_eq!((cash_of(&s, &json!("r")), &s["products"][0]["stock"]), (2100.0, &json!(6)));
        act(&mut s, "directSale", json!([[{ "productId": "te", "quantity": 1 }], "u"])).unwrap(); // sin detalle: todo efectivo
        assert_eq!(cash_of(&s, &json!("r")), 2600.0);
    }

    #[test]
    fn maquinas_parte_en_cero_y_no_queda_negativa() {
        let mut s = salon(); // sin el campo, como una instalación anterior
        assert!(act(&mut s, "setMachines", json!(["out", 100, ""])).is_err());
        act(&mut s, "setMachines", json!(["set", 5000, ""])).unwrap();
        act(&mut s, "setMachines", json!(["out", 2000, "premio"])).unwrap();
        complete(&mut s, &mut || "x".into());
        assert_eq!(s["machinesCash"], 3000);
    }

    #[test]
    fn la_boleta_lleva_la_fecha_arriba_una_sola_vez() {
        let mut s = salon();
        let reply = act(&mut s, "directSale", json!([[{ "productId": "te", "quantity": 1 }], "u"])).unwrap();
        let lines: Vec<&str> = reply.body["ticket"]["lines"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        println!("{}", lines.join("\n"));
        assert_eq!(lines[0].trim().len(), "14/11/2023 19:13".len());
        assert!(lines[0].contains("/11/2023 ") && lines.iter().all(|l| l.encode_utf16().count() <= 35));
        assert!(!lines[1..].iter().any(|l| l.contains("Fecha") || l.contains("2023")));
    }

    #[test]
    fn dividir_entre_dos_no_pierde_pesos() {
        for total_te in [2, 3] { // 1.000 (par) y 1.500; con montos impares a mano
            let mut s = salon();
            s["clients"] = json!([{ "id": "c", "name": "Beto" }, { "id": "d", "name": "Ana" }]);
            let cart = json!([{ "productId": "te", "quantity": total_te }]);
            let total = 500 * total_te;
            let split = |a: i64, b: i64, other: &str| json!({ "split": [{ "client_id": "c", "amount": a }, { "client_id": other, "amount": b }] });
            assert!(act(&mut s, "directSale", json!([cart, "u", split(total / 2, total / 2 + 1, "d")])).is_err(), "no suma");
            assert!(act(&mut s, "directSale", json!([cart, "u", split(total / 2, total - total / 2, "c")])).is_err(), "mismo cliente");
            assert!(act(&mut s, "directSale", json!([cart, "u", split(total / 2, total - total / 2, "z")])).is_err(), "cliente que no existe");
            assert_eq!(list(&s, "sales").len(), 0);
            act(&mut s, "directSale", json!([cart, "u", split(333, total - 333, "d")])).unwrap();
            assert_eq!(list(&s, "sales").iter().map(|v| f(&v["total"])).sum::<f64>(), total as f64);
            assert_eq!(cash_of(&s, &json!("r")), 0.0);
            let first = s["sales"][0]["id"].clone();
            act(&mut s, "payDebt", json!(["c", "cash", first])).unwrap();
            assert_eq!((cash_of(&s, &json!("r")), &s["sales"][1]["status"]), (333.0, &json!("open")));
            act(&mut s, "voidSale", json!([first])).unwrap();
            assert_eq!((cash_of(&s, &json!("r")), &s["sales"][1]["status"]), (0.0, &json!("void")));
        }
    }

    #[test]
    fn pagar_desde_maquinas() {
        let mut s = salon();
        s["machinesCash"] = json!(10000);
        complete(&mut s, &mut || "nuevo".into());
        assert_eq!(s["clients"][0]["favorite_machines"], false);
        act(&mut s, "payMachines", json!(["c", 3000, "premio"])).unwrap();
        act(&mut s, "payMachines", json!([{ "name": "Carla" }, 1000, "premio"])).unwrap();
        for bad in [json!(["c", 0, "x"]), json!(["c", 100, " "]), json!(["c", 99999, "x"]), json!(["zz", 100, "x"])] {
            assert!(act(&mut s, "payMachines", bad).is_err());
        }
        assert_eq!((&s["machinesCash"], list(&s, "machinePayouts").len(), list(&s, "clients").len()), (&json!(6000), 2, 2));
        act(&mut s, "setMachineFavorite", json!(["c", true])).unwrap();
        assert_eq!(s["clients"][0]["favorite_machines"], true);
        act(&mut s, "setMachineFavorite", json!(["c", false])).unwrap();
        assert_eq!(s["clients"][0]["favorite_machines"], false);
    }

    #[test]
    fn un_compuesto_no_vende_mas_que_su_base() {
        let mut s = salon();
        let r = act(&mut s, "directSale", json!([[{ "productId": "combo", "quantity": 4 }, { "productId": "pan", "quantity": 3 }], "u"])).unwrap();
        assert!(!r.changed && s["products"][0]["stock"] == 10);
    }

    #[test]
    fn digito_verificador() {
        for (rut, dv) in [("12345678", '5'), ("11111111", '1'), ("6", 'K'), ("76086428", '5')] {
            assert_eq!(rut_digit(rut), dv, "{rut}");
        }
    }
}
