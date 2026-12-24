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
    let known = rows.iter().all(|(value, _)| [20000, 10000, 5000, 2000, 1000, 500, 100, 50].contains(value));
    if !rows.is_empty() && (!known || rows.iter().map(|(value, n)| value * n).sum::<i64>() != cash) {
        return Err("Los billetes y monedas no suman el efectivo".into());
    }
    Ok(rows.iter().map(|(value, n)| json!({ "value": value, "count": n })).collect())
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
    if !admin && ADMIN_ONLY.contains(&action) {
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
            return Ok(vec![arg(0).clone(), me.clone(), json!(at)]);
        }
        "sellToTable" => cart(arg(1)).and(has(state, "tables", arg(0)).map(drop))?,
        "directSale" => cart(arg(0))?,
        "migrateTable" => {}
        "openCashRegister" if register_open => return Err("La caja ya está abierta".into()),
        "closeCashRegister" if !register_open => return Err("La caja ya está cerrada".into()),
        "openCashRegister" | "closeCashRegister" => {
            let cash = if action == "openCashRegister" { "initialCash" } else { "finalCash" };
            let total = whole(&arg(0)[cash])?;
            out[0] = json!({ cash: total, "cashDetail": bills(&arg(0)["cashDetail"], total)?, "inventorySnapshot": count(state, &arg(0)["inventorySnapshot"])? });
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
            out[0] = only(arg(0), &["name", "color", "ball_icon"], &["hourly_rate"], &[])?;
            filled(&out[0]["name"])?;
            if !admin {
                out[0]["hourly_rate"] = json!(6000);
            }
        }
        "addProduct" | "updateProduct" => {
            let i = usize::from(action == "updateProduct");
            if i == 1 {
                has(state, "products", arg(0))?;
            }
            out[i] = only(arg(i), &["name", "category"], &["price", "stock", "low_stock_threshold"], &[])?;
        }
        "deleteProduct" => drop(has(state, "products", arg(0))?),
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
        name if crate::torneos::ACTIONS.contains(&name) => {} // se validan en torneos.rs
        "setClientMode" => return Ok(args.to_vec()),
        "markReviewed" | "setRateMode" | "updatePrintSetting" | "updateAppSettings" => {}
        _ => return Err("Acción desconocida".into()),
    }
    out.push(me.clone());
    Ok(out)
}
