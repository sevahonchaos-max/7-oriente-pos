//! Lo que la pantalla puede pedir. El estado vive aquí; la pantalla recibe una copia sin claves.

use crate::datos::{self, Db, Opened, RECORDS};
use crate::logica::{self, Env};
use crate::{Res, VERSION, permisos};
use chrono::{Local, Utc};
use rusqlite::Connection;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;

pub struct App {
    state: Value,
    db: Option<Db>,
    locked: Option<Connection>,
    /// Registros cambiados que aún no están en disco; si guardar falla, se reintenta con el siguiente cambio.
    unsaved: BTreeSet<(usize, usize)>,
    downloads: PathBuf,
}

fn uid() -> String {
    datos::hex(&datos::random::<16>())
}

fn seed() -> Value {
    let table = |name: &str, color: &str, ball: &str, rate: i64, order: i64| {
        json!({ "id": uid(), "name": name, "color": color, "ball_icon": ball, "hourly_rate": rate, "status": "free", "started_at": null,
                "accumulated_seconds": 0, "current_session_id": null, "current_cash_register_id": null, "sort_order": order })
    };
    let product = |name: &str, category: &str, price: i64, stock: i64, low: i64| json!({ "id": uid(), "name": name, "category": category, "price": price, "stock": stock, "low_stock_threshold": low });
    json!({
        "users": [
            { "id": uid(), "username": "admin", "password": "1234", "full_name": "Administrador General", "role": "admin", "active": true },
            { "id": uid(), "username": "empleado1", "password": "1234", "full_name": "Camila Rojas", "role": "empleado", "active": true }
        ],
        "currentUserId": null, "clientMode": "LOCAL", "notifications": [], "cashRegisters": [], "currentCashRegisterId": null,
        "tables": [
            table("Mesa 1", "#1F5C42", "1", 6000, 1), table("Mesa 2", "#2A6FDB", "2", 6000, 2),
            table("Mesa 3", "#7A2E2E", "7", 7000, 3), table("Mesa VIP", "#C08A2E", "8", 9000, 4)
        ],
        "sessions": [], "reservations": [],
        "schedules": [
            { "id": uid(), "scope": "global", "table_id": null, "days_of_week": [5, 6], "start_time": "20:00", "end_time": "23:59", "kind": "surcharge", "percent": 20, "active": true },
            { "id": uid(), "scope": "global", "table_id": null, "days_of_week": [1, 2, 3, 4], "start_time": "12:00", "end_time": "17:00", "kind": "discount", "percent": 20, "active": true }
        ],
        "products": [
            product("Cerveza Cristal 350cc", "Bebidas", 2200, 48, 15), product("Agua mineral 500cc", "Bebidas", 1200, 30, 10),
            product("Bebida cola 350cc", "Bebidas", 1500, 12, 15), product("Papas fritas", "Snacks", 2500, 20, 10),
            product("Maní salado", "Snacks", 1800, 9, 15), product("Taco de pool (arriendo)", "Accesorios", 1000, 25, 5), product("Tiza pool", "Accesorios", 500, 40, 10)
        ],
        "sales": [],
        "printSettings": { "open_cash": "ask", "close_cash": "ask", "start_table": "ask", "pay_table": "ask", "direct_sale": "ask", "migrate_table": "ask" },
        "logs": [],
        "appSettings": { "theme": "dark", "primary_color": "#1F7A54", "accent_color": "#C08A2E", "secondary_color": "#4A362B", "ticket_width": "80mm" }
    })
}

/// Completa ajustes que falten y cambia las claves escritas por su huella.
fn normalize(state: &mut Value) {
    let mut settings = json!({ "printer_method": "direct", "printer_baud": 9600, "printer_cut": true, "printer_drawer": true });
    if let (Some(s), Some(own)) = (settings.as_object_mut(), state["appSettings"].as_object()) {
        s.extend(own.clone());
        // El violeta era el valor de fábrica anterior; un color elegido a mano se respeta.
        if s.get("primary_color").and_then(Value::as_str).is_some_and(|c| c.eq_ignore_ascii_case("#7C6FEF")) {
            s.insert("primary_color".into(), json!("#1F7A54"));
        }
    }
    state["appSettings"] = settings;
    for u in state["users"].as_array_mut().into_iter().flatten() {
        let plain = u["password"].as_str().unwrap_or_default().to_owned();
        if !plain.starts_with("pbkdf2$") {
            u["factory"] = json!(plain == "1234");
            u["password"] = json!(datos::hash_password(&plain));
        }
    }
    state["currentUserId"] = Value::Null;
}

fn error(message: impl Into<String>) -> Value {
    json!({ "error": message.into() })
}

impl App {
    pub fn open(dir: &std::path::Path, downloads: PathBuf) -> Res<App> {
        let mut app = App {
            state: Value::Null,
            db: None,
            locked: None,
            unsaved: BTreeSet::new(),
            downloads,
        };
        match datos::open(dir)? {
            Opened::Ready(db) => app.start(db)?,
            Opened::Locked(con) => app.locked = Some(con),
        }
        Ok(app)
    }

    fn start(&mut self, db: Db) -> Res<()> {
        let stored = db.load()?;
        self.db = Some(db);
        match stored {
            Some((state, missing)) => {
                self.state = state;
                normalize(&mut self.state);
                if missing > 0 {
                    self.note("data_missing", format!("Faltan {missing} registros: alguien modificó los datos por fuera de la app"), true)?;
                    self.save(false)?;
                }
            }
            None => self.replace(seed())?,
        }
        Ok(())
    }

    /// Cambia todos los datos por otros.
    fn replace(&mut self, mut state: Value) -> Res<()> {
        let plain: Vec<(String, String)> = state["users"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|u| u["role"] == "admin" && u["active"] == true && !u["password"].as_str().unwrap_or("pbkdf2$").starts_with("pbkdf2$"))
            .map(|u| (u["id"].as_str().unwrap_or_default().into(), u["password"].as_str().unwrap_or_default().into()))
            .collect();
        normalize(&mut state);
        let before = std::mem::replace(&mut self.state, state);
        if let Err(e) = self.save(true) {
            self.state = before;
            return Err(e);
        }
        for (id, password) in plain {
            self.db()?.trust(&id, &password)?;
        }
        self.trust_admins()
    }

    fn db(&mut self) -> Res<&mut Db> {
        self.db.as_mut().ok_or_else(|| "Los datos están bloqueados".into())
    }

    fn save(&mut self, wipe: bool) -> Res<()> {
        if wipe {
            self.unsaved = (0..RECORDS.len()).flat_map(|l| (0..self.len(l)).map(move |i| (l, i)).collect::<Vec<_>>()).collect();
        }
        let Some(db) = self.db.as_mut() else { return Err("Los datos están bloqueados".into()) };
        db.save(&self.state, self.unsaved.iter().map(|&(l, i)| (RECORDS[l], i)), wipe)?;
        self.unsaved.clear();
        Ok(())
    }

    fn len(&self, list: usize) -> usize {
        self.state[RECORDS[list]].as_array().map_or(0, Vec::len)
    }

    fn note(&mut self, action: &str, text: String, review: bool) -> Res<()> {
        let mut env = Env {
            now: Utc::now().timestamp_millis(),
            uid: &mut uid,
            verify: &datos::check_password,
        };
        logica::log(&mut self.state, &mut env, action, text, &Value::Null, review)?;
        self.unsaved.insert((0, self.len(0) - 1));
        Ok(())
    }

    fn trust_admins(&mut self) -> Res<()> {
        let admins: Vec<String> = self.state["users"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|u| u["role"] == "admin" && u["active"] == true)
            .filter_map(|u| u["id"].as_str().map(Into::into))
            .collect();
        self.db()?.keep_trusted(&admins)
    }

    fn user(&self) -> Option<Value> {
        self.state["users"]
            .as_array()?
            .iter()
            .find(|u| u["id"] == self.state["currentUserId"] && u["active"] == true)
            .cloned()
    }

    /// Lo que ve la pantalla: todo menos las claves. Las listas largas van aparte.
    fn rest(&self) -> Map<String, Value> {
        let mut rest: Map<String, Value> = self
            .state
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| !RECORDS.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for u in rest.get_mut("users").and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(u) = u.as_object_mut() {
                u.shift_remove("password");
            }
        }
        rest
    }

    fn full(&self) -> Value {
        let mut all = self.rest();
        for list in RECORDS {
            all.insert(list.into(), self.state[list].clone());
        }
        json!({ "state": all, "version": VERSION, "update": crate::READY.get() })
    }

    pub fn handle(&mut self, path: &str, body: &Value) -> Value {
        if path == "estado" {
            // Al abrir o recargar siempre se pide la clave: si no, quien llega usa la sesión del anterior.
            self.state["currentUserId"] = Value::Null;
            return if self.locked.is_some() { json!({ "locked": true }) } else { self.full() };
        }
        let result = match path {
            "abrir" => self.unlock(body["password"].as_str().unwrap_or_default()),
            _ if self.db.is_none() => Err("Los datos están bloqueados".into()),
            "accion" => self.act(body["name"].as_str().unwrap_or_default(), body["args"].as_array().map_or(&[], Vec::as_slice)),
            "copia" => self.backup(),
            "restaurar" => self.restore(body["text"].as_str().unwrap_or_default(), body["name"].as_str().unwrap_or_default()),
            #[cfg(feature = "prueba")]
            "_leer" => Ok(self.state.clone()),
            #[cfg(feature = "prueba")]
            "_poner" => {
                self.state = body.clone();
                self.save(true).map(|()| json!({}))
            }
            _ => Err("No existe".into()),
        };
        result.unwrap_or_else(error)
    }

    fn unlock(&mut self, password: &str) -> Res<Value> {
        let con = self.locked.take().ok_or("Los datos ya están abiertos")?;
        match datos::unlock(con, password) {
            Ok(db) => self.start(db).map(|()| self.full()),
            Err(con) => {
                self.locked = Some(con);
                Err("Esa no es la clave de un administrador".into())
            }
        }
    }

    fn act(&mut self, name: &str, args: &[Value]) -> Res<Value> {
        let now = Utc::now().timestamp_millis();
        let mut typed = None; // (usuario, clave escrita) cuando la llave debe quedar bajo una clave nueva
        let args = if name == "login" {
            args.to_vec()
        } else {
            let user = self.user().ok_or("Vuelve a entrar con tu clave")?;
            let mut full = permisos::check(&self.state, &user, name, args, now)?;
            let patch = match name {
                "addUser" => full.get_mut(0),
                "updateUser" => full.get_mut(1),
                _ => None,
            };
            if let Some(patch) = patch
                && let Some(plain) = patch["password"].as_str().map(str::to_owned)
            {
                patch["password"] = json!(datos::hash_password(&plain));
                patch["factory"] = json!(false);
                typed = Some((args.first().cloned().unwrap_or_default(), plain));
            }
            full
        };

        // Los únicos registros que una acción puede tocar: los nuevos, la última línea del
        // historial, las cuentas abiertas y la caja en curso.
        let lens: Vec<usize> = (0..RECORDS.len()).map(|l| self.len(l)).collect();
        let mut live: Vec<(usize, usize, Value)> = vec![];
        for (l, list) in RECORDS.iter().enumerate() {
            for (i, r) in self.state[*list].as_array().into_iter().flatten().enumerate() {
                if (*list == "logs" && i + 1 == lens[l]) || r["status"] == "open" {
                    live.push((l, i, r.clone()));
                }
            }
        }
        let mut env = Env {
            now,
            uid: &mut uid,
            verify: &datos::check_password,
        };
        let reply = logica::run(&mut self.state, name, &args, &mut env)?;
        let mut out = reply.body;
        if !reply.changed {
            return Ok(Value::Object(out));
        }
        let mut changed: Vec<(usize, usize)> = live.into_iter().filter(|(l, i, r)| self.state[RECORDS[*l]][*i] != *r).map(|(l, i, _)| (l, i)).collect();
        for (l, &len) in lens.iter().enumerate() {
            changed.extend((len..self.len(l)).map(|i| (l, i)));
        }
        self.unsaved.extend(changed.iter().copied());

        let keys = self.save(false).and_then(|()| self.renew_keys(name, &args, typed));
        if let Err(e) = keys {
            out.insert("warning".into(), json!(format!("No se pudo guardar en este equipo. No cierres la ventana. {e}")));
        }
        out.insert("rest".into(), Value::Object(self.rest()));
        out.insert("changed".into(), changed.iter().map(|&(l, i)| json!([RECORDS[l], i, self.state[RECORDS[l]][i]])).collect());
        Ok(Value::Object(out))
    }

    /// Mantiene la llave de los datos bajo la clave vigente de cada administrador activo.
    fn renew_keys(&mut self, name: &str, args: &[Value], typed: Option<(Value, String)>) -> Res<()> {
        let (id, password) = match name {
            "login" => (self.state["currentUserId"].clone(), args.get(1).and_then(Value::as_str).unwrap_or_default().to_owned()),
            "addUser" => (
                self.state["users"].as_array().and_then(|u| u.last()).map_or(Value::Null, |u| u["id"].clone()),
                typed.map(|t| t.1).unwrap_or_default(),
            ),
            "updateUser" | "deleteUser" => typed.unwrap_or_default(),
            _ => return Ok(()),
        };
        let admin = self.state["users"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|u| u["id"] == id && u["role"] == "admin" && u["active"] == true);
        if admin && !password.is_empty() {
            self.db()?.trust(id.as_str().unwrap_or_default(), &password)?;
        }
        self.trust_admins()
    }

    fn admin(&self) -> Res<Value> {
        self.user()
            .filter(|u| u["role"] == "admin")
            .ok_or_else(|| "Eso solo lo puede hacer un administrador".into())
    }

    fn backup(&mut self) -> Res<Value> {
        let user = self.admin()?;
        self.note(
            "backup_save",
            format!("{} guardó una copia de los datos", user["full_name"].as_str().unwrap_or_default()),
            false,
        )?;
        self.save(false)?;
        let path = self.downloads.join(format!("7oriente-copia-{}.json", Local::now().format("%Y-%m-%d-%H%M%S")));
        let copy = json!({ "version": VERSION, "saved_at": Utc::now().to_rfc3339(), "state": self.state });
        std::fs::write(&path, copy.to_string()).map_err(|e| format!("No se pudo escribir la copia: {e}"))?;
        let mut out = self.full();
        out["path"] = json!(path);
        Ok(out)
    }

    fn restore(&mut self, text: &str, name: &str) -> Res<Value> {
        let user = self.admin()?;
        let mut state = serde_json::from_str::<Value>(text).ok().map(|mut v| v["state"].take()).unwrap_or_default();
        let lists = ["users", "tables", "products", "schedules", "reservations", "notifications"];
        let whole = RECORDS.iter().chain(&lists).all(|l| state[*l].is_array())
            && state["printSettings"].is_object()
            && state["appSettings"].is_object()
            && state["users"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|u| u["role"] == "admin" && u["active"] == true && u["password"].is_string());
        if !whole {
            return Err("Ese archivo no es una copia de 7 Oriente".into());
        }
        let mut env = Env {
            now: Utc::now().timestamp_millis(),
            uid: &mut uid,
            verify: &datos::check_password,
        };
        let text = format!("Datos reemplazados por la copia {name}, por {}", user["full_name"].as_str().unwrap_or_default());
        logica::log(&mut state, &mut env, "backup_restore", text, &Value::Null, false)?;
        self.replace(state)?;
        Ok(self.full())
    }
}
