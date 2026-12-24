//! Datos en SQLite, con cada registro cifrado (AES-256-GCM).
//!
//! La llave es distinta en cada instalación. Se guarda protegida por Windows, para abrir sin
//! preguntar en este equipo, y además bajo la clave de cada administrador, para poder abrir la
//! carpeta si se lleva a otro PC.

use crate::Res;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value, json};
use std::num::NonZeroU32;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

/// Listas que crecen sin límite: se guardan registro a registro. Solo agregan o reemplazan en su lugar.
pub const RECORDS: [&str; 5] = ["logs", "sales", "sessions", "cashRegisters", "tournaments"];

const ROUNDS: NonZeroU32 = NonZeroU32::new(600_000).unwrap();

/// (nombre o id, contenido cifrado)
type Rows = Vec<(String, Vec<u8>)>;

pub enum Opened {
    Ready(Db),
    /// La carpeta viene de otro equipo o de otro usuario de Windows.
    Locked(Connection),
}

pub struct Db {
    con: Connection,
    raw: [u8; 32],
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut out = [0; N];
    SystemRandom::new().fill(&mut out).expect("generador de números de Windows");
    out
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    (s.len().is_multiple_of(2) && s.is_ascii()).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect())?
}

fn derive(password: &str, salt: &[u8]) -> [u8; 32] {
    let mut out = [0; 32];
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, ROUNDS, salt, password.as_bytes(), &mut out);
    out
}

pub fn hash_password(password: &str) -> String {
    let salt = random::<16>();
    format!("pbkdf2${}${}", hex(&salt), hex(&derive(password, &salt)))
}

pub fn check_password(stored: &str, typed: &str) -> bool {
    let mut parts = stored.split('$').skip(1).map(unhex);
    let (Some(Some(salt)), Some(Some(hash))) = (parts.next(), parts.next()) else {
        return false;
    };
    pbkdf2::verify(pbkdf2::PBKDF2_HMAC_SHA256, ROUNDS, &salt, typed.as_bytes(), &hash).is_ok()
}

fn cipher(raw: &[u8; 32]) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&AES_256_GCM, raw).expect("llave de 32 bytes"))
}

/// `label` ata el contenido a su sitio: un registro copiado sobre otro no se puede abrir.
fn seal(raw: &[u8; 32], label: &str, plain: &[u8]) -> Vec<u8> {
    let nonce = random::<NONCE_LEN>();
    let mut body = plain.to_vec();
    cipher(raw)
        .seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(label), &mut body)
        .expect("cifrado");
    [nonce.as_slice(), &body].concat()
}

fn unseal(raw: &[u8; 32], label: &str, sealed: &[u8]) -> Option<Vec<u8>> {
    let (nonce, body) = sealed.split_at_checked(NONCE_LEN)?;
    let mut body = body.to_vec();
    let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
    let plain = cipher(raw).open_in_place(nonce, Aad::from(label), &mut body).ok()?;
    Some(plain.to_vec())
}

/// Protege o abre bytes con la cuenta de Windows actual.
fn windows_seal(data: &[u8], open: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    // SAFETY: `input` apunta a `data`, que vive toda la llamada y Windows solo lee; `out` lo reserva
    // Windows, se copia con el largo que él informa y se libera una vez con LocalFree.
    unsafe {
        let ok = if open {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok == 0 {
            return None;
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Some(bytes)
    }
}

fn put_key(con: &Connection, name: &str, value: &[u8]) -> Res<()> {
    con.execute("INSERT OR REPLACE INTO llaves VALUES (?1, ?2)", params![name, value])
        .map(drop)
        .map_err(|e| e.to_string())
}

pub fn open(dir: &Path) -> Res<Opened> {
    let setup = || -> rusqlite::Result<(Connection, Rows)> {
        let con = Connection::open(dir.join("7oriente.db"))?;
        con.execute_batch(
            "PRAGMA journal_mode = TRUNCATE; PRAGMA synchronous = FULL;
             CREATE TABLE IF NOT EXISTS llaves (nombre TEXT PRIMARY KEY, valor BLOB NOT NULL);
             CREATE TABLE IF NOT EXISTS registros (orden INTEGER PRIMARY KEY, lista TEXT NOT NULL, id TEXT NOT NULL, valor BLOB NOT NULL, UNIQUE (lista, id));",
        )?;
        let keys = con
            .prepare("SELECT nombre, valor FROM llaves")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok((con, keys))
    };
    let (con, keys) = setup().map_err(|e| format!("No se pudo abrir la base de datos: {e}"))?;
    if keys.is_empty() {
        let raw = random::<32>();
        put_key(&con, "equipo", &windows_seal(&raw, false).ok_or("Windows no pudo proteger la llave")?)?;
        return Ok(Opened::Ready(Db { con, raw }));
    }
    let own: Option<[u8; 32]> = keys.iter().find(|k| k.0 == "equipo").and_then(|k| windows_seal(&k.1, true)?.try_into().ok());
    Ok(match own {
        Some(raw) => Opened::Ready(Db { con, raw }),
        None => Opened::Locked(con),
    })
}

/// Abre con la clave de un administrador unos datos traídos de otro equipo.
pub fn unlock(con: Connection, password: &str) -> Result<Db, Connection> {
    let keys: Rows = con
        .prepare("SELECT nombre, valor FROM llaves WHERE nombre <> 'equipo'")
        .and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .unwrap_or_default();
    let raw: Option<[u8; 32]> = keys.iter().find_map(|(name, value)| {
        let (salt, sealed) = value.split_at_checked(16)?;
        unseal(&derive(password, salt), name, sealed)?.try_into().ok()
    });
    match raw {
        Some(raw) => {
            if let Some(own) = windows_seal(&raw, false) {
                let _ = put_key(&con, "equipo", &own); // si falla, solo volverá a pedir la clave
            }
            Ok(Db { con, raw })
        }
        None => Err(con),
    }
}

impl Db {
    /// Permite abrir los datos en otro equipo con la clave de este administrador.
    pub fn trust(&self, user: &str, password: &str) -> Res<()> {
        let salt = random::<16>();
        put_key(&self.con, user, &[salt.as_slice(), &seal(&derive(password, &salt), user, &self.raw)].concat())
    }

    /// Retira las llaves de quienes ya no son administradores activos.
    pub fn keep_trusted(&self, admins: &[String]) -> Res<()> {
        let names: Vec<String> = self
            .con
            .prepare("SELECT nombre FROM llaves WHERE nombre <> 'equipo'")
            .and_then(|mut q| q.query_map([], |r| r.get(0))?.collect())
            .map_err(|e| e.to_string())?;
        for name in names.iter().filter(|n| !admins.contains(n)) {
            self.con.execute("DELETE FROM llaves WHERE nombre = ?1", [name]).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Estado guardado y cuántos registros faltan o no se pueden abrir; None si la base está vacía.
    pub fn load(&self) -> Res<Option<(Value, usize)>> {
        let read = |list: &str| -> rusqlite::Result<Rows> {
            self.con
                .prepare_cached("SELECT id, valor FROM registros WHERE lista = ?1 ORDER BY orden")?
                .query_map([list], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        };
        let decode = |list: &str, id: &str, value: &[u8]| -> Option<Value> { serde_json::from_slice(&unseal(&self.raw, &format!("{list}|{id}"), value)?).ok() };
        let rest = self
            .con
            .query_row("SELECT valor FROM registros WHERE lista = 'resto'", [], |r| r.get::<_, Vec<u8>>(0))
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(rest) = rest else {
            let any: i64 = self.con.query_row("SELECT count(*) FROM registros", [], |r| r.get(0)).map_err(|e| e.to_string())?;
            return if any == 0 {
                Ok(None)
            } else {
                Err("La base de datos está incompleta: alguien la modificó por fuera".into())
            };
        };
        let mut state = decode("resto", "estado", &rest).ok_or("La base de datos está dañada o alguien la modificó por fuera")?;
        let counts = state["cuentas"].take();
        let mut missing = 0;
        for name in RECORDS {
            let rows = read(name).map_err(|e| e.to_string())?;
            let list: Vec<Value> = rows.iter().filter_map(|(id, v)| decode(name, id, v)).collect();
            missing += (counts[name].as_u64().unwrap_or(0) as usize).saturating_sub(list.len());
            state[name] = Value::Array(list);
        }
        if let Some(s) = state.as_object_mut() {
            s.shift_remove("cuentas");
        }
        Ok(Some((state, missing)))
    }

    /// Guarda en una sola transacción los registros indicados y el resto del estado.
    pub fn save(&mut self, state: &Value, changed: impl Iterator<Item = (&'static str, usize)>, wipe: bool) -> Res<()> {
        let raw = self.raw;
        let write = || -> rusqlite::Result<()> {
            let tx = self.con.transaction()?;
            if wipe {
                tx.execute("DELETE FROM registros", [])?;
            }
            {
                let mut put = tx.prepare_cached("INSERT INTO registros (lista, id, valor) VALUES (?1, ?2, ?3) ON CONFLICT (lista, id) DO UPDATE SET valor = excluded.valor")?;
                let mut store = |list: &str, id: &str, value: &Value| put.execute(params![list, id, seal(&raw, &format!("{list}|{id}"), value.to_string().as_bytes())]);
                for (list, i) in changed {
                    let record = &state[list][i];
                    store(list, record["id"].as_str().unwrap_or_default(), record)?;
                }
                let mut rest: Map<String, Value> = state
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(k, _)| !RECORDS.contains(&k.as_str()))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                rest.insert(
                    "cuentas".into(),
                    RECORDS.iter().map(|n| (n.to_string(), json!(state[n].as_array().map_or(0, Vec::len)))).collect(),
                );
                store("resto", "estado", &Value::Object(rest))?;
            }
            tx.commit()
        };
        write().map_err(|e| e.to_string())
    }
}
