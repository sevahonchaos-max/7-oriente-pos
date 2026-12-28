//! Actualizaciones firmadas. Se bajan mientras la app está abierta y se instalan al volver a abrirla,
//! para no cambiar nada en medio de un turno.
//!
//! Paquete: firma en hexadecimal, salto de línea, versión, salto de línea, el .exe nuevo.
//! La firma cubre la versión y el programa.

use crate::{Res, VERSION, datos};
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey};
use std::fs;
use std::path::Path;
use std::time::Duration;

const PUBLIC_KEY: &[u8] = include_bytes!("../clave-publica.der");
const FILE: &str = "actualizacion.update";

/// Versión y programa, solo si la firma es válida y es más nueva que la instalada.
fn verify(package: &[u8]) -> Res<(&str, &[u8])> {
    let split = |b: &'_ [u8]| b.iter().position(|c| *c == b'\n');
    let end = split(package).ok_or("archivo incompleto")?;
    let (signature, signed) = (&package[..end], &package[end + 1..]);
    let signature = std::str::from_utf8(signature).ok().and_then(datos::unhex).ok_or("archivo incompleto")?;
    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, PUBLIC_KEY)
        .verify(signed, &signature)
        .map_err(|_| "la firma no es válida")?;
    let end = split(signed).ok_or("archivo incompleto")?;
    let version = std::str::from_utf8(&signed[..end]).map_err(|_| "versión ilegible")?;
    if version <= VERSION {
        return Err("no es más nueva que la instalada".into());
    }
    Ok((version, &signed[end + 1..]))
}

/// Instala lo ya descargado. Devuelve true si hay que volver a abrir el programa.
pub fn install(dir: &Path, exe: &Path) -> Res<bool> {
    let file = dir.join(FILE);
    let Ok(package) = fs::read(&file) else { return Ok(false) };
    fs::remove_file(&file).map_err(|e| e.to_string())?; // pase lo que pase, no se reintenta en bucle
    let (_, program) = verify(&package)?;

    // Respaldo por si la versión nueva trae un error.
    let data = dir.join("7oriente.db");
    if data.exists() {
        fs::copy(&data, dir.join("antes-de-actualizar.db")).map_err(|e| e.to_string())?;
    }
    let (new, old) = (exe.with_extension("nuevo"), exe.with_extension("anterior"));
    fs::write(&new, program).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&old); // puede no existir
    fs::rename(exe, &old).map_err(|e| e.to_string())?;
    if let Err(e) = fs::rename(&new, exe) {
        fs::rename(&old, exe).map_err(|e| e.to_string())?;
        return Err(e.to_string());
    }
    Ok(true)
}

pub fn get(url: &str, limit: u64) -> Res<Vec<u8>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(900)))
        .build()
        .into();
    agent
        .get(url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(limit).read_to_vec())
        .map_err(|e| e.to_string())
}

/// Baja la versión publicada si es más nueva y la deja lista. Devuelve su número.
pub fn download(dir: &Path, base: &str) -> Res<Option<String>> {
    let latest = String::from_utf8(get(&format!("{base}version.txt"), 100)?).map_err(|e| e.to_string())?;
    if latest.trim() <= VERSION {
        return Ok(None);
    }
    let package = get(&format!("{base}7oriente.update"), 200 << 20)?;
    let version = verify(&package)?.0.to_owned();
    let part = dir.join("actualizacion.parte");
    fs::write(&part, &package).and_then(|()| fs::rename(&part, dir.join(FILE))).map_err(|e| e.to_string())?;
    Ok(Some(version))
}
