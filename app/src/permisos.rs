//! Quién puede hacer qué, y si lo que llega de la pantalla tiene sentido. La pantalla también
//! lo limita, pero lo que vale es esto.

use crate::Res;
use serde_json::{Map, Value, json};

const ADMIN_ONLY: [&str; 14] = [
    "addUser",
    "updateUser",
    "deleteUser",
    "addProduct",
    "updateProduct",
    "deleteProduct",
    "addSchedule",
    "deleteSchedule",
    "setRateMode",
    "updatePrintSetting",
    "updateAppSettings",
    "setClientMode",
    "markReviewed",
    "restore",
];

fn whole(v: &Value) -> Res<i64> {
    v.as_f64()
        .filter(|n| n.fract() == 0.0 && (0.0..=1e9).contains(n))
        .map(|n| n as i64)
        .ok_or_else(|| "Hay una cantidad que no es válida".into())
}

fn filled(v: &Value) -> Res<()> {
    if v.as_str().is_some_and(|s| !s.trim().is_empty() && s.len() <= 500) {
        Ok(())
    } else {
        Err("Falta completar un campo".into())
    }
}

/// Deja solo los campos conocidos y comprueba los numéricos.
fn only(v: &Value, text: &[&str], numbers: &[&str], other: &[&str]) -> Res<Value> {
    let mut out = Map::new();
    for (k, v) in v.as_object().ok_or("Datos incompletos")? {
        let k_ = k.as_str();
        if text.contains(&k_) {
            filled(v)?;
        } else if numbers.contains(&k_) {
            whole(v)?;
        } else if !other.contains(&k_) {
            continue;
        }
        out.insert(k.clone(), v.clone());
    }
    Ok(Value::Object(out))
}

fn has<'a>(state: &'a Value, list: &str, id: &Value) -> Res<&'a Value> {
    state[list]
        .as_array()
        .into_iter()
        .flatten()
        .find(|e| e["id"] == *id)
        .ok_or_else(|| "Eso ya no existe. Vuelve a intentarlo".into())
}

fn cart(v: &Value) -> Res<()> {
    let lines = v.as_array().filter(|l| !l.is_empty()).ok_or("No hay productos elegidos")?;
    for (i, l) in lines.iter().enumerate() {
        if whole(&l["quantity"])? < 1 || lines[..i].iter().any(|o| o["productId"] == l["productId"]) {
            return Err("Hay una cantidad que no es válida".into());
        }
    }
    Ok(())
}

/// Billetes y monedas contados. Son opcionales, pero si vienen deben sumar el efectivo.
fn bills(v: &Value, cash: i64) -> Res<Value> {
    let rows: Vec<(i64, i64)> = v.as_array().into_iter().flatten().map(|r| Ok((whole(&r["value"])?, whole(&r["count"])?))).collect::<Res<_>>()?;
    let known = rows.iter().all(|(value, _)| [20000, 10000, 5000, 2000, 1000, 500, 100, 50, 10].contains(value));
    if !rows.is_empty() && (!known || rows.iter().map(|(value, n)| value * n).sum::<i64>() != cash) {
        return Err("Los billetes y monedas no suman el efectivo".into());
    }
    Ok(rows.iter().map(|(value, n)| json!({ "value": value, "count": n })).collect())
}

/// Cómo se paga: solo los campos conocidos. Que sume lo que corresponde lo revisa `logica`.
fn payment(v: &Value) -> Res<Value> {
    if v.is_null() {
        return Ok(Value::Null);
    }
    let mut out = only(v, &[], &["tip"], &["client_id", "waiter_id", "note"])?;
    if v["note"].as_str().is_some_and(|s| s.len() > 1000) {
        return Err("La observación es muy larga".into());
    }
    let paid = if v["payments"].is_null() { json!({}) } else { v["payments"].clone() };
    out["payments"] = only(&paid, &[], &["cash", "debit", "credit", "transfer"], &[])?;
    if !v["split"].is_null() {
        let parts = v["split"].as_array().filter(|p| p.len() == 2).ok_or("La división es entre 2")?;
        out["split"] = parts.iter().map(|p| only(p, &["client_id", "method"], &["amount"], &[])).collect::<Res<Vec<_>>>()?.into();
    }
    Ok(out)
}

/// Campos de la app anterior: código único, tipo y productos base que existan y no sean compuestos.
fn product(state: &Value, p: &Value, id: &Value) -> Res<()> {
    let products = || state["products"].as_array().into_iter().flatten();
    if products().any(|o| o["id"] != *id && !p["code"].is_null() && o["code"] == p["code"]) {
        return Err("Producto ya Existe en la Base de Datos".into());
    }
    if ["subcategory", "description"].iter().any(|k| !p[*k].is_null() && p[*k].as_str().is_none_or(|s| s.len() > 500)) || !(p["no_stock"].is_null() || p["no_stock"].is_boolean()) {
        return Err("Hay un campo que no es válido".into());
    }
    for c in p["components"].as_array().into_iter().flatten() {
        if whole(&c["quantity"])? < 1 || !has(state, "products", &c["product_id"])?["components"].as_array().is_none_or(Vec::is_empty) || c["product_id"] == *id {
            return Err("Hay un producto base que no es válido".into());
        }
    }
    Ok(())
}

/// El conteo debe traer todos los productos; el nombre se toma del inventario, no de la pantalla.
fn count(state: &Value, v: &Value) -> Res<Value> {
    let rows = state["products"].as_array().into_iter().flatten().map(|p| {
        let row = v
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r["product_id"] == p["id"])
            .ok_or("Falta contar algún producto")?;
        Ok(json!({ "product_id": p["id"], "name": p["name"], "counted_stock": whole(&row["counted_stock"])? }))
    });
    rows.collect()
}

/// Devuelve los argumentos completos para `logica::run`, con quien actúa tomado de la sesión.
pub fn check(state: &Value, user: &Value, action: &str, args: &[Value], now: i64) -> Res<Vec<Value>> {
    let admin = user["role"] == "admin";
    let classic = crate::clasica::ACTIONS.contains(&action);
    if !admin && (ADMIN_ONLY.contains(&action) || classic && !crate::clasica::EMPLOYEE.contains(&action)) {
        return Err("Eso solo lo puede hacer un administrador".into());
    }
    let me = &user["id"];
    let arg = |i: usize| args.get(i).unwrap_or(&Value::Null);
    let register_open = !state["currentCashRegisterId"].is_null();
    let mut out: Vec<Value> = args.to_vec();

    match action {
        "logout" => return Ok(vec![]),
        "startTable" | "pauseTable" | "resumeTable" => {
            let table = has(state, "tables", arg(0))?;
            if action == "startTable" && table["status"] != "free" {
                return Err("La mesa ya está en uso".into());
            }
        }
        "deleteTable" if has(state, "tables", arg(0))?["status"] != "free" => return Err("Una mesa en uso no se puede eliminar".into()),
        "deleteTable" => {}
        "payTable" => {
            has(state, "tables", arg(0))?;
            // Se cobra lo que se mostró al abrir el cobro; esa hora no puede ser cualquiera.
            let at = arg(1).as_f64().unwrap_or(0.0) as i64;
            if at > now + 1000 || at < now - 10 * 60_000 {
                return Err("La cuenta quedó abierta mucho rato. Vuelve a abrir el cobro".into());
            }
            return Ok(vec![arg(0).clone(), me.clone(), json!(at), payment(arg(2))?]);
        }
        "sellToTable" => {
            cart(arg(1)).and(has(state, "tables", arg(0)))?;
            let note = arg(2).as_str().unwrap_or_default().chars().take(300).collect::<String>();
            return Ok(vec![arg(0).clone(), arg(1).clone(), me.clone(), json!(note)]);
        }
        "directSale" => {
            cart(arg(0))?;
            return Ok(vec![arg(0).clone(), me.clone(), payment(arg(1))?]);
        }
        "migrateTable" => {}
        "openCashRegister" if register_open => return Err("La caja ya está abierta".into()),
        "closeCashRegister" if !register_open => return Err("La caja ya está cerrada".into()),
        "openCashRegister" | "closeCashRegister" => {
            let cash = if action == "openCashRegister" { "initialCash" } else { "finalCash" };
            let total = whole(&arg(0)[cash])?;
            let snapshot = count(state, &arg(0)["inventorySnapshot"])?;
            out[0] = json!({ cash: total, "cashDetail": bills(&arg(0)["cashDetail"], total)?, "inventorySnapshot": snapshot, "notes": arg(0)["notes"].as_str().unwrap_or_default().chars().take(300).collect::<String>() });
        }
        "adjustStock" => {
            has(state, "products", arg(0))?;
            whole(&json!(arg(1).as_f64().unwrap_or(0.5).abs()))?;
            filled(arg(2)).map_err(|_| "Falta el motivo")?;
        }
        "updateTable" => {
            let table = has(state, "tables", arg(0))?;
            out[1] = only(arg(1), &["name", "color", "ball_icon"], &["hourly_rate"], &[])?;
            if !admin && out[1].get("hourly_rate").is_some_and(|r| r.as_f64() != table["hourly_rate"].as_f64()) {
                return Err("La tarifa solo la cambia un administrador".into());
            }
        }
        "addTable" => {
            out[0] = only(arg(0), &["name", "color", "ball_icon", "kind"], &["hourly_rate"], &[])?;
            filled(&out[0]["name"])?;
            if !["cartas", "domino"].contains(&out[0]["kind"].as_str().unwrap_or("cartas")) {
                return Err("Ese tipo de mesa no existe".into());
            }
            if !admin {
                out[0]["hourly_rate"] = json!(6000);
            }
        }
        "addProduct" | "updateProduct" => {
            let i = usize::from(action == "updateProduct");
            if i == 1 {
                has(state, "products", arg(0))?;
            }
            out[i] = only(arg(i), &["name", "category", "code"], &["price", "stock", "low_stock_threshold", "cost", "type"], &["subcategory", "description", "no_stock", "components"])?;
            product(state, &out[i], if i == 1 { arg(0) } else { &Value::Null })?;
            if i == 0 && out[0]["code"].is_null() {
                out[0]["code"] = json!(crate::clasica::next_code(state));
            }
        }
        "deleteProduct" => {
            has(state, "products", arg(0))?;
            let uses = |p: &&Value| p["components"].as_array().into_iter().flatten().any(|c| c["product_id"] == *arg(0));
            if let Some(p) = state["products"].as_array().into_iter().flatten().find(uses) {
                return Err(format!("Es producto base de {}. Quítalo de ahí primero", p["name"].as_str().unwrap_or_default()));
            }
        }
        "addReservation" => {
            has(state, "tables", &arg(0)["table_id"])?;
            filled(&arg(0)["customer_name"])?;
        }
        "deleteReservation" => drop(has(state, "reservations", arg(0))?),
        "addSchedule" => drop(whole(&arg(0)["percent"])?),
        "deleteSchedule" => drop(has(state, "schedules", arg(0))?),
        "addNotification" => filled(arg(0))?,
        "addUser" | "updateUser" => {
            let i = usize::from(action == "updateUser");
            out[i] = only(arg(i), &["username", "full_name", "role", "password"], &[], &["active"])?;
            let (new, id) = (&out[i], if i == 1 { arg(0) } else { &Value::Null });
            if new["password"] == "1234" {
                return Err("Elige una clave distinta de 1234".into());
            }
            if i == 0 {
                filled(&new["password"]).and(filled(&new["username"])).and(filled(&new["full_name"]))?;
            } else {
                has(state, "users", id)?;
            }
            if state["users"].as_array().into_iter().flatten().any(|u| u["id"] != *id && u["username"] == new["username"]) {
                return Err("Ese usuario ya existe".into());
            }
            // Nadie puede quitarse a sí mismo el acceso de administrador.
            if id == me && (new.get("active") == Some(&json!(false)) || new.get("role").is_some_and(|r| r != "admin")) {
                return Err("No puedes quitarte tu propio acceso".into());
            }
        }
        "deleteUser" if arg(0) == me => return Err("No puedes eliminar tu propio usuario".into()),
        "deleteUser" => drop(has(state, "users", arg(0))?),
        "payDebt" => out.resize(3, Value::Null), // cliente, medio y, si se paga un solo cargo, cuál
        _ if classic => {} // se validan en clasica.rs
        "updateAppSettings" if !arg(0)["min_minutes"].is_null() && whole(&arg(0)["min_minutes"])? > 59 => return Err("Máximo para ingreso son 59 min !".into()),
        name if crate::torneos::ACTIONS.contains(&name) => {} // se validan en torneos.rs
        "setClientMode" => return Ok(args.to_vec()),
        "markReviewed" | "setRateMode" | "updatePrintSetting" | "updateAppSettings" => {}
        _ => return Err("Acción desconocida".into()),
    }
    out.push(me.clone());
    Ok(out)
}
