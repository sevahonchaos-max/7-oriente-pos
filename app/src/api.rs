//! Lo que la pantalla puede pedir. El estado vive aquí; la pantalla recibe una copia sin claves.

use crate::datos::{self, Db, Opened, RECORDS};
use crate::logica::{self, Env};
use crate::{Res, VERSION, clasica, permisos, torneos};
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
    /// Sube con cada cambio guardado: el celular solo baja los datos si cambió.
    version: u64,
}

fn uid() -> String {
    datos::hex(&datos::random::<16>())
}

/// Instalación nueva: cuatro mesas iguales y nada de ejemplo. El inventario y los horarios empiezan vacíos.
fn seed() -> Value {
    let table = |n: i64| {
        json!({ "id": uid(), "name": format!("Mesa {n}"), "color": "#1F5C42", "ball_icon": n.to_string(), "hourly_rate": 6000, "status": "free", "started_at": null,
                "accumulated_seconds": 0, "current_session_id": null, "current_cash_register_id": null, "sort_order": n })
    };
    json!({
        "users": [
            { "id": uid(), "username": "admin", "password": "1234", "full_name": "Administrador", "role": "admin", "active": true },
            { "id": uid(), "username": "empleado1", "password": "1234", "full_name": "Empleado 1", "role": "empleado", "active": true }
        ],
        "currentUserId": null, "clientMode": "LOCAL", "notifications": [], "cashRegisters": [], "currentCashRegisterId": null,
        "tables": [table(1), table(2), table(3), table(4)],
        "sessions": [], "reservations": [], "schedules": [], "products": [], "sales": [],
        "printSettings": { "open_cash": "ask", "close_cash": "ask", "start_table": "ask", "pay_table": "ask", "direct_sale": "ask", "migrate_table": "ask" },
        "logs": [], "tournaments": [],
        "appSettings": { "theme": "dark", "primary_color": "#1F7A54", "accent_color": "#C08A2E", "secondary_color": "#4A362B", "ticket_width": "80mm" }
    })
}

/// Completa ajustes que falten y cambia las claves escritas por su huella.
fn normalize(state: &mut Value) {
    let mut settings = json!({ "printer_method": "system", "printer_baud": 9600, "printer_cut": true, "printer_drawer": true });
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
    clasica::complete(state, &mut uid);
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
            version: 0,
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
        self.version += 1;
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

    /// El link para el celular. Sin `on` solo dice cómo va.
    fn phone(&mut self, on: Option<bool>) -> Res<Value> {
        let user = self.admin()?;
        let Some(on) = on else { return Ok(json!({ "phone": crate::celular::status() })) };
        self.note("phone_link", format!("{} {} el link para mirar desde el celular", user["full_name"].as_str().unwrap_or_default(), if on { "activó" } else { "apagó" }), false)?;
        self.save(false)?;
        if on { crate::celular::turn_on() } else { crate::celular::turn_off() }
        let mut out = self.full();
        out["phone"] = crate::celular::status();
        Ok(out)
    }

    /// Un administrador activo, con su huella, o nada.
    pub fn phone_user(&self, name: &Value) -> Value {
        self.state["users"].as_array().into_iter().flatten().find(|u| u["username"] == *name && u["role"] == "admin" && u["active"] == true).cloned().unwrap_or_default()
    }

    /// Lo que ve el celular: lo abierto y los últimos 7 días, para no bajar años de historial con datos móviles.
    pub fn phone_view(&self, user: &Value, seen: &Value) -> Value {
        if *seen == json!(self.version) {
            return json!({ "same": true });
        }
        let since = (Utc::now() - chrono::Duration::days(7)).to_rfc3339();
        let register = &self.state["currentCashRegisterId"];
        let mut all = self.rest();
        for list in RECORDS {
            let recent = |r: &&Value| {
                r["status"] == "open"
                    || !register.is_null() && r["cash_register_id"] == *register
                    || ["created_at", "started_at", "opened_at", "closed_at", "paid_at"].iter().any(|k| r[*k].as_str().is_some_and(|t| t >= since.as_str()))
            };
            all.insert(list.into(), self.state[list].as_array().into_iter().flatten().filter(recent).cloned().collect());
        }
        // Una caja que cerró dentro del plazo pudo abrir antes: van también todas sus ventas.
        let shifts: Vec<Value> = all["cashRegisters"].as_array().into_iter().flatten().map(|r| r["id"].clone()).collect();
        let kept = |s: &&Value| s["status"] == "open" || s["created_at"].as_str().is_some_and(|t| t >= since.as_str()) || shifts.contains(&s["cash_register_id"]) || shifts.contains(&s["paid_register_id"]);
        all.insert("sales".into(), self.state["sales"].as_array().into_iter().flatten().filter(kept).cloned().collect());
        all.insert("currentUserId".into(), user.clone());
        json!({ "state": all, "seen": self.version })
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
            "imprimir" => self.user().ok_or("Vuelve a entrar con tu clave".into()).and_then(|_| {
                let lines: Vec<&str> = body["lines"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                let file = cfg!(feature = "prueba").then(|| self.downloads.join("boleta.pdf"));
                crate::imprimir::ticket(&lines, body["social"] == true, file.as_deref()).map(|()| json!({}))
            }),
            "copia" => self.backup(),
            "celular" => self.phone(body["on"].as_bool()),
            "vieja" => self.sync(body["confirm"] == true),
            "salir" => std::process::exit(0), // cada acción ya quedó guardada
            "calculadora" => std::process::Command::new("calc").spawn().map(|_| json!({})).map_err(|e| e.to_string()),
            "exportar" => self.export(&body["name"], &body["rows"]),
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

    /// Una tabla para Excel, en Descargas. Con punto y coma y marca UTF-8, como la espera Excel en español.
    fn export(&self, name: &Value, rows: &Value) -> Res<Value> {
        self.user().ok_or("Vuelve a entrar con tu clave")?;
        let cell = |v: &Value| {
            let s = v.as_str().map_or_else(|| v.to_string(), |s| if s.starts_with(['=', '+', '-', '@']) && s.parse::<f64>().is_err() { format!("'{s}") } else { s.into() });
            format!("\"{}\"", s.replace('"', "\"\""))
        };
        let lines: Vec<String> = rows.as_array().into_iter().flatten().map(|r| r.as_array().into_iter().flatten().map(cell).collect::<Vec<_>>().join(";")).collect();
        let name: String = name.as_str().unwrap_or("Export").chars().filter(|c| c.is_alphanumeric() || " -".contains(*c)).take(60).collect();
        let path = self.downloads.join(format!("{name} {}.csv", Local::now().format("%Y-%m-%d %H%M%S")));
        std::fs::write(&path, format!("\u{feff}{}\r\n", lines.join("\r\n"))).map_err(|e| format!("No se pudo escribir el archivo: {e}"))?;
        if !cfg!(feature = "prueba") {
            let _ = std::process::Command::new("explorer").arg(&path).spawn(); // si no hay Excel, igual quedó en Descargas
        }
        Ok(json!({ "path": path }))
    }

    /// Cambiar una clave sabiendo la actual: no hace falta ser administrador, pero sí conocerla.
    fn change_password(&self, args: &[Value]) -> Res<Vec<Value>> {
        let word = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or_default();
        let user = self.state["users"].as_array().into_iter().flatten().find(|u| u["username"] == word(0) && u["active"] == true).ok_or("El Usuario ingresado no existe, revisar !")?;
        if !datos::check_password(user["password"].as_str().unwrap_or_default(), word(1)) {
            return Err("Actualización Fallida, Clave Antigua no Corresponde".into());
        }
        if word(2).trim().is_empty() || word(2) == "1234" {
            return Err("Elige una clave distinta de 1234".into());
        }
        Ok(vec![user["id"].clone(), json!({ "password": word(2) }), self.state["currentUserId"].clone()])
    }

    fn act(&mut self, name: &str, args: &[Value]) -> Res<Value> {
        let now = Utc::now().timestamp_millis();
        let mut typed = None; // (usuario, clave escrita) cuando la llave debe quedar bajo una clave nueva
        let args = if name == "login" {
            args.to_vec()
        } else {
            let user = self.user().ok_or("Vuelve a entrar con tu clave")?;
            let mut full = if name == "changePassword" { self.change_password(args)? } else { permisos::check(&self.state, &user, name, args, now)? };
            let patch = match name {
                "addUser" => full.get_mut(0),
                "updateUser" | "changePassword" => full.get_mut(1),
                _ => None,
            };
            if let Some(patch) = patch
                && let Some(plain) = patch["password"].as_str().map(str::to_owned)
            {
                patch["password"] = json!(datos::hash_password(&plain));
                patch["factory"] = json!(false);
                typed = Some((if name == "changePassword" { full[0].clone() } else { args.first().cloned().unwrap_or_default() }, plain));
            }
            full
        };
        let name = if name == "changePassword" { "updateUser" } else { name };

        // Los únicos registros que una acción puede tocar: los nuevos, la última línea del
        // historial, las cuentas abiertas, la caja en curso y los torneos en juego.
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
        let act = if torneos::ACTIONS.contains(&name) { torneos::run } else if clasica::ACTIONS.contains(&name) { clasica::run } else { logica::run };
        let reply = act(&mut self.state, name, &args, &mut env)?;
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

    /// Trae los datos de la app anterior. Sin `confirm` solo devuelve la lista de cambios.
    fn sync(&mut self, confirm: bool) -> Res<Value> {
        let user = self.admin()?;
        #[cfg(not(feature = "prueba"))]
        let old = crate::vieja::read()?;
        #[cfg(feature = "prueba")]
        let old = match std::env::var("VIEJA_7O") {
            Ok(file) => serde_json::from_str(&std::fs::read_to_string(file).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?,
            Err(_) => crate::vieja::read()?,
        };
        let mut state = self.state.clone();
        let mut env = Env {
            now: Utc::now().timestamp_millis(),
            uid: &mut uid,
            verify: &datos::check_password,
        };
        let changes = crate::vieja::apply(&mut state, &old, &user["id"], &mut env)?;
        if !confirm {
            return Ok(json!({ "changes": changes }));
        }
        let path = self.backup()?["path"].take();
        state["logs"] = self.state["logs"].clone(); // con la copia recién anotada
        let count = |l: &str| state[l].as_array().map_or(0, Vec::len);
        let text = format!("Datos traídos de la app anterior: {} mesas, {} productos, {} clientes. Copia previa en {}", count("tables"), count("products"), count("clients"), path.as_str().unwrap_or_default());
        logica::log(&mut state, &mut env, "old_app_sync", text, &user["id"], false)?;
        clasica::complete(&mut state, &mut uid);
        let before = std::mem::replace(&mut self.state, state);
        if let Err(e) = self.save(true) {
            self.state = before;
            self.unsaved.clear(); // el disco sigue como estaba
            return Err(e);
        }
        Ok(self.full())
    }

    fn restore(&mut self, text: &str, name: &str) -> Res<Value> {
        let user = self.admin()?;
        let mut state = serde_json::from_str::<Value>(text).ok().map(|mut v| v["state"].take()).unwrap_or_default();
        if state["tournaments"].is_null() {
            state["tournaments"] = json!([]); // copia anterior a los torneos
        }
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
