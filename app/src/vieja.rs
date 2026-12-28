//! Trae el estado de la app anterior del salón: caja, mesas en juego, inventario, clientes y deudas.
//! `read` la consulta sin escribir en ella; `apply` arma el estado nuevo y la lista de lo que cambia.

use crate::Res;
use crate::logica::{Env, cash_of, f, find, iso, list, money, num, push, stock_moves, text, update};
use chrono::{Local, NaiveDateTime, TimeZone};
use serde_json::{Value, json};
use std::collections::HashSet;

/// El motor de esa base puede estar instalado en 64 o en 32 bits: se prueba con los dos.
pub fn read() -> Res<Value> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let script = std::env::temp_dir().join(format!("7oriente-vieja-{}.ps1", std::process::id()));
    std::fs::write(&script, concat!("\u{feff}", include_str!("vieja.ps1"))).map_err(|e| e.to_string())?;
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let mut result = Err(String::new());
    for bits in ["System32", "SysWOW64"] {
        let out = std::process::Command::new(format!(r"{windows}\{bits}\WindowsPowerShell\v1.0\powershell.exe"))
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&script)
            .creation_flags(NO_WINDOW)
            .output();
        result = out.map_err(|e| e.to_string()).and_then(|o| serde_json::from_slice::<Value>(&o.stdout).map_err(|_| "No se pudo leer la app anterior".into())).and_then(|v| match v["error"].as_str() {
            Some(e) => Err(e.into()),
            None => Ok(v),
        });
        if !matches!(&result, Err(e) if !e.starts_with("No encuentro")) {
            break;
        }
    }
    let _ = std::fs::remove_file(&script); // es temporal: si queda, Windows lo limpia
    result
}

fn rows<'a>(old: &'a Value, name: &str) -> &'a [Value] {
    old[name].as_array().map_or(&[], Vec::as_slice)
}

fn word(v: &Value) -> String {
    if v.is_null() { String::new() } else { text(v).trim().into() }
}

/// Hora local de la app anterior, sin pasar de ahora.
fn millis(v: &Value, now: i64) -> i64 {
    NaiveDateTime::parse_from_str(v.as_str().unwrap_or_default(), "%Y-%m-%dT%H:%M:%S").ok().and_then(|t| Local.from_local_datetime(&t).earliest()).map_or(now, |t| t.timestamp_millis().min(now))
}

fn clock(ms: i64) -> String {
    Local.timestamp_millis_opt(ms).single().map(|t| t.format("%d/%m %H:%M").to_string()).unwrap_or_default()
}

fn same(a: &Value, b: &str) -> bool {
    !b.is_empty() && word(a).to_lowercase() == b.to_lowercase()
}

/// Pone `item` sobre el que ya existe (el mismo de antes, o uno que calce) o lo agrega. Devuelve su id y si es nuevo.
fn place(state: &mut Value, name: &str, id: String, used: &mut HashSet<String>, fits: impl Fn(&Value) -> bool, item: &Value, fresh: Value) -> Res<(Value, bool)> {
    let free = |e: &&Value| !used.contains(&text(&e["id"]));
    let found = list(state, name).iter().filter(free).find(|e| e["id"] == json!(id)).or_else(|| list(state, name).iter().filter(free).find(|e| fits(e))).map(|e| e["id"].clone());
    let new = found.is_none();
    let id = found.unwrap_or(json!(id));
    if new {
        let mut e = fresh;
        e["id"] = id.clone();
        push(state, name, e)?;
    }
    update(state, name, &id, item);
    used.insert(text(&id));
    Ok((id, new))
}

/// Sincronizar de nuevo no puede pisar lo que ya se trabajó aquí.
fn check(state: &Value) -> Res<()> {
    let register = &state["currentCashRegisterId"];
    let own = |v: &Value| v["imported"] != true;
    if !register.is_null() && find(state, "cashRegisters", register).is_some_and(own) || list(state, "tables").iter().any(|t| t["status"] != "free" && find(state, "sessions", &t["current_session_id"]).is_none_or(own)) {
        return Err("Primero cobra las mesas y cierra la caja de esta app".into());
    }
    let touched = |s: &Value| own(s) || s["status"] != "open" || s["imported_items"] != json!(s["items"].as_array().map_or(0, Vec::len)) || s["migration_history"].as_array().is_some_and(|m| !m.is_empty());
    let worked = !register.is_null()
        && (list(state, "sales").iter().any(|s| own(s) && s["cash_register_id"] == *register || s["paid_register_id"] == *register)
            || find(state, "cashRegisters", register).and_then(|r| r["moves"].as_array()).into_iter().flatten().any(own)
            || list(state, "sessions").iter().any(|s| s["cash_register_id"] == *register && touched(s))
            || list(state, "tables").iter().any(|t| t["status"] == "paused"));
    if worked { Err("Ya se trabajó en esta app después de sincronizar. Cobra las mesas y cierra la caja antes de hacerlo otra vez".into()) } else { Ok(()) }
}

/// Deja en `state` lo que tiene la app anterior y devuelve los cambios, agrupados, para mostrarlos antes de guardar.
pub fn apply(state: &mut Value, old: &Value, actor: &Value, env: &mut Env) -> Res<Vec<Value>> {
    check(state)?;
    if rows(old, "mesas").is_empty() {
        return Err("La app anterior no tiene mesas. No se cambió nada".into());
    }
    let now = env.now;
    let (mut cash, mut tables, mut goods, mut people, mut other): (Vec<String>, Vec<String>, Vec<String>, Vec<String>, Vec<String>) = Default::default();

    // Fuera lo de una sincronización previa que siga abierto: se vuelve a traer como está ahora.
    let before: Vec<Value> = list(state, "sales").iter().filter(|s| s["imported"] == true && s["status"] == "open").map(|s| s["id"].clone()).collect();
    let register = state["currentCashRegisterId"].take();
    for l in ["sales", "sessions", "cashRegisters"] {
        if let Some(l) = state[l].as_array_mut() {
            l.retain(|e| !(e["imported"] == true && (e["status"] == "open" || !register.is_null() && e["cash_register_id"] == register)));
        }
    }

    // Inventario. Los productos con EsPool 99 son las tarifas de las mesas.
    let mut used = HashSet::new();
    let mut ids: Vec<(Value, Value)> = vec![]; // el de la app anterior y el de esta
    let previous = state["products"].clone();
    for p in rows(old, "productos").iter().filter(|p| f(&p["EsPool"]) != 99.0) {
        let (name, code) = (word(&p["NombreProducto"]), word(&p["CodigoBarras"]));
        let category = Some(word(&p["Categoria"]).to_uppercase()).filter(|c| !c.is_empty()).unwrap_or_else(|| "GENERAL".into());
        let mut item = json!({
            "name": name, "category": category, "subcategory": word(&p["Subcategoria"]).to_uppercase(), "description": word(&p["DescripProducto"]), "price": num(f(&p["Prec_UnitVenta"])),
            "cost": num(f(&p["Prec_UnitCompra"])), "stock": num(f(&p["Stock"])), "no_stock": f(&p["TipoProducto"]) != 2.0 && f(&p["FlagRebaja"]) != 1.0, "components": []
        });
        if !code.is_empty() {
            item["code"] = json!(code);
        }
        let fits = |e: &Value| same(&e["code"], &code) || same(&e["name"], &name);
        let (id, _) = place(state, "products", format!("vieja-producto-{}", text(&p["IdProducto"])), &mut used, fits, &item, json!({ "low_stock_threshold": 15 }))?;
        ids.push((p["IdProducto"].clone(), id));
        let subcategory = word(&p["Subcategoria"]).to_uppercase();
        for (name, top) in [(&category, None), (&subcategory, Some(&category))] {
            let parent = top.and_then(|t| list(state, "categories").iter().find(|c| c["parent"].is_null() && c["name"] == json!(t))).map_or(Value::Null, |c| c["id"].clone());
            if !name.is_empty() && !list(state, "categories").iter().any(|c| c["parent"] == parent && c["name"] == json!(name)) {
                let c = json!({ "id": (env.uid)(), "name": name, "parent": parent });
                push(state, "categories", c)?;
            }
        }
    }
    let here = |v: &Value| ids.iter().find(|(o, _)| o == v).map_or(Value::Null, |(_, id)| id.clone());
    for (_, id) in &ids {
        let parts: Vec<Value> = rows(old, "bases").iter().filter(|b| here(&b["IdPadre"]) == *id && !here(&b["IdBase"]).is_null()).map(|b| json!({ "product_id": here(&b["IdBase"]), "quantity": num(f(&b["StockRebaja"])) })).collect();
        update(state, "products", id, &json!({ "components": parts }));
    }
    if let Some(l) = state["products"].as_array_mut() {
        l.retain(|p| used.contains(&text(&p["id"])) || !text(&p["id"]).starts_with("vieja-"));
    }

    // Lo servido en una mesa abierta: allá se descuenta al pagar y aquí al servir.
    let line = |c: &Value| json!({ "product_id": here(&c["IdProducto"]), "name": word(&c["NombreProducto"]), "quantity": num(f(&c["CantidadArticulo"])), "unit_price": num(f(&c["PrecioUnitario"])) });
    let active = |c: &Value| rows(old, "mesas").iter().any(|m| m["Id"] == c["Mesa"] && f(&m["MesaActiva"]) == 1.0);
    for c in rows(old, "consumos").iter().filter(|c| active(c)) {
        let moves = find(state, "products", &here(&c["IdProducto"])).map(|p| stock_moves(p, f(&c["CantidadArticulo"]))).unwrap_or_default();
        for (id, quantity) in moves {
            let left = find(state, "products", &id).map_or(0.0, |p| f(&p["stock"])) - quantity;
            update(state, "products", &id, &json!({ "stock": num(left) }));
        }
    }
    let was = |id: &Value| previous.as_array().into_iter().flatten().find(|p| p["id"] == *id);
    for (_, id) in &ids {
        let p = find(state, "products", id).cloned().unwrap_or_default();
        let (name, stock) = (text(&p["name"]), f(&p["stock"]));
        let mut notes = vec![];
        if stock < 0.0 {
            update(state, "products", id, &json!({ "stock": 0 }));
            notes.push(format!("allá daría {}, queda en 0", text(&num(stock))));
        }
        let stock = stock.max(0.0);
        match was(id) {
            None => goods.push(format!("Nuevo: {name}, {}, stock {}", money(f(&p["price"])), text(&num(stock)))),
            Some(b) => {
                if f(&b["price"]) != f(&p["price"]) {
                    notes.insert(0, format!("precio {} → {}", money(f(&b["price"])), money(f(&p["price"]))));
                }
                if f(&b["stock"]) != stock {
                    notes.insert(0, format!("stock {} → {}", text(&b["stock"]), text(&num(stock))));
                }
                if b["name"] != p["name"] {
                    notes.insert(0, format!("antes {}", text(&b["name"])));
                }
                if !notes.is_empty() {
                    goods.push(format!("{name}: {}", notes.join(", ")));
                }
                continue;
            }
        }
        if let (Some(last), false) = (goods.last_mut(), notes.is_empty()) {
            last.push_str(&format!(" ({})", notes.join(", ")));
        }
    }
    for p in previous.as_array().into_iter().flatten().filter(|p| find(state, "products", &p["id"]).is_none()) {
        goods.push(format!("Se quita: {}", text(&p["name"])));
    }

    // Caja en curso: el fondo, lo vendido en el turno en una sola línea, y cada retiro o ingreso.
    let mut shift = Value::Null;
    if let Some(c) = rows(old, "caja").first().filter(|c| f(&c["Estado"]) == 1.0) {
        let opened = millis(&c["FechaEstado"], now);
        shift = json!((env.uid)());
        let moves: Vec<Value> = rows(old, "movimientos")
            .iter()
            .flat_map(|m| [("in", "Ingreso"), ("out", "Retiro")].map(|(kind, field)| (kind, f(&m[field]), m)))
            .filter(|(_, amount, _)| *amount > 0.0)
            .map(|(kind, amount, m)| json!({ "kind": kind, "amount": num(amount), "note": format!("{} ({}, app anterior)", word(&m["Comentario"]), word(&m["Usuario"])), "by": actor, "at": iso(millis(&m["Fecha"], now)), "imported": true }))
            .collect();
        let count: Vec<Value> = list(state, "products").iter().map(|p| json!({ "product_id": p["id"], "name": p["name"], "counted_stock": p["stock"] })).collect();
        push(state, "cashRegisters", json!({
            "id": shift, "imported": true, "status": "open", "opened_at": iso(opened), "opened_by": actor, "initial_cash": num(f(&c["FondoCaja"])), "initial_cash_detail": [], "initial_inventory_snapshot": count,
            "closed_at": null, "closed_by": null, "final_cash": null, "final_inventory_snapshot": null, "users_involved": [actor], "notes": "Traída de la app anterior", "moves": moves
        }))?;
        state["currentCashRegisterId"] = shift.clone();
        cash.push(format!("Caja abierta el {} con {}", clock(opened), money(f(&c["FondoCaja"]))));
        let v = rows(old, "ventas").first().unwrap_or(&Value::Null);
        let (efectivo, debit, transfer) = (f(&v["Efectivo"]), f(&v["Debito"]), f(&v["Transferencia"]) + f(&v["Otro"]));
        let total = efectivo + debit + transfer;
        if total != 0.0 {
            let id = (env.uid)();
            push(state, "sales", json!({
                "id": id, "imported": true, "kind": "direct", "ref": "Ventas del turno en la app anterior", "table_id": null, "session_id": null, "cash_register_id": shift, "total": num(total),
                "payments": { "cash": num(efectivo), "debit": num(debit), "credit": 0, "transfer": num(transfer) }, "created_by": actor, "created_at": iso(now), "items": []
            }))?;
            cash.push(format!("Ventas del turno: {} en efectivo, {} en débito, {} en transferencia y otros", money(efectivo), money(debit), money(transfer)));
        }
        for m in &moves {
            cash.push(format!("{} de {}: {}", if m["kind"] == "in" { "Ingreso" } else { "Retiro" }, money(f(&m["amount"])), text(&m["note"])));
        }
        cash.push(format!("Efectivo esperado en caja: {}", money(f(&c["FondoCaja"]) + cash_of(state, &shift))));
    } else {
        cash.push("La caja está cerrada en la app anterior: aquí también queda cerrada".into());
    }

    // Mesas: quedan las de la app anterior, más las de cartas y dominó, que allá no existen.
    let mut used = HashSet::new();
    let had = state["tables"].clone();
    for (i, m) in rows(old, "mesas").iter().enumerate() {
        let (name, n) = (word(&m["EtiquetaBoton"]), f(&m["Id"]) as i64);
        let name = if name.is_empty() { format!("Mesa {n}") } else { name };
        let rate = rows(old, "productos").iter().find(|p| same(&p["CodigoBarras"], &word(&m["NombreBoton"]))).map(|p| num(f(&p["Prec_UnitVenta"])));
        let mut item = json!({ "name": name, "status": "free", "started_at": null, "accumulated_seconds": 0, "current_session_id": null, "current_cash_register_id": null, "sort_order": i + 1 });
        if let Some(rate) = &rate {
            item["hourly_rate"] = rate.clone();
        }
        let fresh = json!({ "color": "#1F5C42", "ball_icon": ((n - 1).rem_euclid(15) + 1).to_string(), "hourly_rate": 6000 });
        let (id, new) = place(state, "tables", format!("vieja-mesa-{n}"), &mut used, |t| t["kind"].is_null() && same(&t["name"], &name), &item, fresh)?;
        let now_rate = find(state, "tables", &id).map_or(0.0, |t| f(&t["hourly_rate"]));
        let old_rate = had.as_array().into_iter().flatten().find(|t| t["id"] == id).map_or(now_rate, |t| f(&t["hourly_rate"]));
        if new {
            tables.push(format!("Nueva: {name}, {} por hora", money(now_rate)));
        } else if old_rate != now_rate {
            tables.push(format!("{name}: tarifa {} → {}", money(old_rate), money(now_rate)));
        }
        if f(&m["MesaActiva"]) == 1.0 {
            let (start, session) = (millis(&m["HoraInicio"], now), json!((env.uid)()));
            let items: Vec<Value> = rows(old, "consumos").iter().filter(|c| c["Mesa"] == m["Id"]).map(line).collect();
            let served: Vec<String> = items.iter().map(|i| format!("{} × {}", text(&i["quantity"]), text(&i["name"]))).collect();
            push(state, "sessions", json!({
                "id": session, "imported": true, "imported_items": items.len(), "table_id": id, "cash_register_id": shift, "started_at": iso(start), "ended_at": null, "started_by": actor, "ended_by": null,
                "accumulated_seconds": 0, "rate_applied": null, "schedule_adjustment_pct": 0, "time_total": 0, "items_total": 0, "grand_total": 0, "items": items, "migration_history": [], "status": "open"
            }))?;
            update(state, "tables", &id, &json!({ "status": "active", "started_at": iso(start), "current_session_id": session, "current_cash_register_id": shift }));
            let minutes = (now - start) / 60_000;
            tables.push(format!("{name}: en juego desde el {}, lleva {} h {:02} min{}", clock(start), minutes / 60, minutes % 60, if served.is_empty() { String::new() } else { format!(", con {}", served.join(", ")) }));
        }
    }
    if let Some(l) = state["tables"].as_array_mut() {
        l.retain(|t| used.contains(&text(&t["id"])) || !t["kind"].is_null());
        l.sort_by_key(|t| (!t["kind"].is_null(), t["sort_order"].as_i64()));
    }
    for t in had.as_array().into_iter().flatten().filter(|t| find(state, "tables", &t["id"]).is_none()) {
        tables.push(format!("Se quita: {}", text(&t["name"])));
    }
    let gone: Vec<Value> = list(state, "reservations").iter().filter(|r| find(state, "tables", &r["table_id"]).is_none()).map(|r| r["id"].clone()).collect();
    if let Some(l) = state["reservations"].as_array_mut().filter(|_| !gone.is_empty()) {
        l.retain(|r| !gone.contains(&r["id"]));
        tables.push(format!("Se quitan {} reservas de esas mesas", gone.len()));
    }

    // Clientes y lo que deben.
    let mut used = HashSet::new();
    let mut clients: Vec<(Value, Value)> = vec![];
    for c in rows(old, "clientes") {
        let (name, rut) = (word(&c["Nombre"]), word(&c["RutCliente"]));
        let rut = if rut.len() < 6 { String::new() } else { rut };
        let item = json!({ "name": name, "nick": word(&c["Apodo"]), "rut": rut, "dv": if rut.is_empty() { String::new() } else { crate::clasica::rut_digit(&rut).into() }, "phone": word(&c["Celular"]), "email": word(&c["Email"]), "notes": word(&c["Observacion"]) });
        let fits = |e: &Value| same(&e["rut"], &rut) || same(&e["name"], &name);
        let (id, new) = place(state, "clients", format!("vieja-cliente-{}", text(&c["IdClientePool"])), &mut used, fits, &item, json!({ "favorite_machines": false }))?;
        clients.push((c["IdClientePool"].clone(), id));
        if new {
            people.push(format!("Nuevo: {name}"));
        }
    }
    let mut open = vec![];
    for d in rows(old, "deudas") {
        let id = json!(format!("vieja-venta-{}", text(&d["IdVenta"])));
        let Some((_, client)) = clients.iter().find(|(o, _)| *o == d["IdClientePool"]) else { continue };
        open.push(id.clone());
        if find(state, "sales", &id).is_some() {
            continue; // ya se cobró o se anuló aquí
        }
        let items: Vec<Value> = rows(old, "detalles")
            .iter()
            .filter(|l| l["IdVenta"] == d["IdVenta"])
            .map(|l| if f(&l["EsPool"]) == 99.0 { json!({ "product_id": null, "name": word(&l["DetallePool"]), "quantity": 1, "unit_price": num(f(&l["PrecioTotal"])) }) } else { line(l) })
            .collect();
        let place = rows(old, "mesas").iter().find(|m| m["Id"] == d["Mesa"]).map_or("Venta directa".into(), |m| word(&m["EtiquetaBoton"]));
        let (total, at) = (f(&d["TotalVenta"]) - f(&d["TotalDescuento"]), millis(&d["FechaVenta"], now));
        push(state, "sales", json!({
            "id": id, "imported": true, "kind": "direct", "ref": place, "table_id": null, "session_id": null, "cash_register_id": null, "client_id": client, "status": "open", "total": num(total),
            "payments": { "cash": 0, "debit": 0, "credit": 0, "transfer": 0 }, "created_by": actor, "created_at": iso(at), "items": items
        }))?;
        if !before.contains(&id) {
            people.push(format!("{} debe {} del {}", find(state, "clients", client).map(|c| text(&c["name"])).unwrap_or_default(), money(total), clock(at)));
        }
    }
    let settled = before.iter().filter(|id| !open.contains(id)).count();
    if settled > 0 {
        people.push(format!("{settled} deudas ya se pagaron en la app anterior: se quitan de pendientes"));
    }

    let mut used = HashSet::new();
    for w in rows(old, "meseros") {
        let name = word(&w["NombreMesero"]).to_uppercase();
        if place(state, "waiters", format!("vieja-mesero-{}", text(&w["IdMesero"])), &mut used, |e| same(&e["name"], &name), &json!({ "name": name }), json!({}))?.1 {
            other.push(format!("Mesero nuevo: {name}"));
        }
    }
    if let Some(a) = rows(old, "ajustes").first() {
        let minutes = json!((f(&a["TiempoMinimo"]) as i64).clamp(0, 59));
        if f(&state["appSettings"]["min_minutes"]) != f(&minutes) {
            other.push(format!("Tiempo mínimo de juego: {} minutos", text(&minutes)));
        }
        state["appSettings"]["min_minutes"] = minutes;
        let percent = ((f(&a["PorcentajeRecargo"]) - 1.0) * 100.0).round();
        let (from, to) = (word(&a["HoraIniRecargo"]), word(&a["HoraFinRecargo"]));
        let was = list(state, "schedules").iter().find(|s| s["classic"] == true).cloned().unwrap_or_default();
        if percent >= 1.0 && from != to && (was["start_time"] != json!(from) || was["end_time"] != json!(to) || f(&was["percent"]) != percent) {
            crate::clasica::run(state, "setSurcharge", &[json!(from), json!(to), num(percent), actor.clone()], env)?;
            other.push(format!("Recargo de {percent}% entre las {from} y las {to}"));
        }
    }

    let groups = [("Caja", cash), ("Mesas", tables), ("Inventario", goods), ("Clientes y deudas", people), ("Otros", other)];
    Ok(groups.into_iter().map(|(title, lines)| json!({ "title": title, "lines": lines })).collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn old() -> Value {
        json!({
            "caja": [{ "Estado": 1, "FechaEstado": "2023-11-14T15:00:00", "FondoCaja": 40000 }], "ventas": [{ "Efectivo": 10000, "Debito": 2000, "Transferencia": 3000, "Otro": null }],
            "movimientos": [{ "Fecha": "2023-11-14T16:00:00", "Ingreso": 0, "Retiro": 5000, "Comentario": "HIELO", "Usuario": "ana" }],
            "mesas": [{ "Id": 1, "EtiquetaBoton": "MESA 1", "NombreBoton": "P1", "MesaActiva": 1, "HoraInicio": "2023-11-14T17:13:20" }, { "Id": 9, "EtiquetaBoton": "MESA 9", "NombreBoton": "P1", "MesaActiva": 0, "HoraInicio": null }],
            "productos": [{ "IdProducto": 1, "CodigoBarras": "P1", "NombreProducto": "POOL", "Prec_UnitVenta": 7000, "EsPool": 99 },
                          { "IdProducto": 3, "CodigoBarras": "780", "NombreProducto": "COCA", "Prec_UnitVenta": 1500, "Stock": 20.0, "TipoProducto": 1, "FlagRebaja": 1, "EsPool": 0, "Categoria": "Bebidas" },
                          { "IdProducto": 4, "CodigoBarras": "C1", "NombreProducto": "PISCOLA", "Prec_UnitVenta": 3500, "Stock": 0, "TipoProducto": 2, "FlagRebaja": 1, "EsPool": 0 }],
            "bases": [{ "IdPadre": 4, "IdBase": 3, "StockRebaja": 1 }],
            "consumos": [{ "Mesa": 1, "IdProducto": 3, "CantidadArticulo": 2, "PrecioUnitario": 1500, "NombreProducto": "COCA" }, { "Mesa": 1, "IdProducto": 4, "CantidadArticulo": 1, "PrecioUnitario": 3500, "NombreProducto": "PISCOLA" }],
            "clientes": [{ "IdClientePool": 7, "RutCliente": 12345678, "Nombre": "PEDRO" }], "deudas": [{ "IdVenta": 102, "FechaVenta": "2023-11-12T10:00:00", "TotalVenta": 8500, "TotalDescuento": 500, "Mesa": 0, "IdClientePool": 7 }],
            "detalles": [], "meseros": [{ "IdMesero": 1, "NombreMesero": "Rosa" }], "ajustes": [{ "TiempoMinimo": 30, "HoraIniRecargo": "22:00", "HoraFinRecargo": "03:00", "PorcentajeRecargo": 1.2 }]
        })
    }

    fn sync(state: &mut Value, old: &Value) -> Res<Vec<Value>> {
        let mut n = list(state, "logs").len() * 1000 + list(state, "sales").len() * 100;
        let mut uid = || { n += 1; format!("n{n}") };
        // 14/11/2023 19:13:20 en Chile
        let now = Local.with_ymd_and_hms(2023, 11, 14, 19, 13, 20).unwrap().timestamp_millis();
        apply(state, old, &json!("u"), &mut Env { now, uid: &mut uid, verify: &|a, b| a == b })
    }

    #[test]
    fn trae_la_app_anterior_sin_duplicar_ni_pisar() {
        let mesa = |id: &str, name: &str| json!({ "id": id, "name": name, "status": "free", "hourly_rate": 6000 });
        let mut s = json!({
            "users": [{ "id": "u", "full_name": "Ana", "role": "admin", "active": true }], "tables": [mesa("a", "Mesa 1"), mesa("b", "Mesa 2"), { "id": "k", "name": "Cartas", "kind": "cartas", "status": "free" }], "sessions": [], "sales": [], "logs": [], "schedules": [],
            "reservations": [], "categories": [], "appSettings": {}, "clients": [], "waiters": [], "currentCashRegisterId": null, "cashRegisters": [], "products": [{ "id": "mio", "name": "Coca", "price": 1000, "stock": 1 }, { "id": "otro", "name": "Pan", "price": 100, "stock": 3 }]
        });
        for _ in 0..2 {
            let changes = sync(&mut s, &old()).unwrap();
            println!("{}", serde_json::to_string_pretty(&changes).unwrap());
            assert_eq!(list(&s, "tables").iter().map(|t| text(&t["name"])).collect::<Vec<_>>(), ["MESA 1", "MESA 9", "Cartas"]);
            let (t, session) = (&s["tables"][0], &s["sessions"][0]);
            assert_eq!((&t["id"], &t["hourly_rate"], &t["status"]), (&json!("a"), &json!(7000), &json!("active")));
            assert_eq!(chrono::DateTime::parse_from_rfc3339(t["started_at"].as_str().unwrap()).unwrap().with_timezone(&Local).format("%H:%M:%S").to_string(), "17:13:20");
            assert_eq!((list(&s, "sessions").len(), session["items"].as_array().unwrap().len()), (1, 2));
            assert_eq!((list(&s, "products").len(), &s["products"][0]["id"], &s["products"][0]["stock"]), (3, &json!("mio"), &json!(17)), "20 menos 2 servidas y 1 de la piscola");
            assert_eq!(40000.0 + cash_of(&s, &s["currentCashRegisterId"]), 45000.0);
            assert_eq!((list(&s, "cashRegisters").len(), list(&s, "sales").len(), list(&s, "clients").len(), list(&s, "waiters").len(), list(&s, "schedules").len()), (1, 2, 1, 1, 1));
            assert_eq!(list(&s, "sales").iter().find(|v| v["status"] == "open").unwrap()["total"], 8000);
        }
        // Repetir sin cambios allá no anuncia inventario ni clientes.
        let again = sync(&mut s.clone(), &old()).unwrap();
        assert!(again[2]["lines"].as_array().unwrap().is_empty() && again[3]["lines"].as_array().unwrap().is_empty() && again[4]["lines"].as_array().unwrap().is_empty());

        // Con trabajo hecho aquí no se pisa nada; una deuda cobrada aquí no revive.
        let before = s.clone();
        let register = s["currentCashRegisterId"].clone();
        update(&mut s, "sales", &json!("vieja-venta-102"), &json!({ "status": "paid", "paid_register_id": register }));
        let worked = s.clone();
        assert!(sync(&mut s, &old()).is_err() && s == worked);
        s = before;
        update(&mut s, "sales", &json!("vieja-venta-102"), &json!({ "status": "paid", "paid_register_id": "otra" }));
        sync(&mut s, &old()).unwrap();
        assert_eq!(find(&s, "sales", &json!("vieja-venta-102")).unwrap()["status"], "paid");
        // Pagada allá: se quita de pendientes. Sin mesas, no se toca nada.
        let mut o = old();
        o["caja"][0]["Estado"] = json!(2);
        o["mesas"] = json!([]);
        assert!(sync(&mut s, &o).is_err());
    }
}
