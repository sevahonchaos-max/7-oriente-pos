//! Mirar el salón desde el celular. Solo lectura: aquí no existe ninguna ruta que cambie datos.
//! Escucha únicamente en este equipo; un túnel de Cloudflare le da un link https al azar que abre en cualquier teléfono.

use crate::api::App;
use crate::{Res, datos};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Entradas vigentes: (ficha, usuario, huella de su clave). Se olvidan al cerrar la app o cambiar la clave.
type Sessions = Mutex<Vec<(String, Value, String)>>;

fn port() -> u16 {
    if cfg!(feature = "prueba") { std::env::var("CELULAR_7O").ok().and_then(|p| p.parse().ok()).unwrap_or(0) } else { 7707 }
}

pub fn listen(app: Arc<Mutex<App>>, dir: &Path) -> Res<()> {
    let listener = TcpListener::bind(("127.0.0.1", port())).map_err(|e| e.to_string())?;
    let _ = DIR.set(dir.into()); // se abre una sola vez
    if dir.join(SAVED).exists() {
        turn_on(); // quedó activado: al abrir la app el link vuelve solo
    }
    let sessions: Arc<Sessions> = Arc::default();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (app, sessions) = (app.clone(), sessions.clone());
            std::thread::spawn(move || serve(stream, &app, &sessions)); // un teléfono sin señal no detiene al resto
        }
    });
    Ok(())
}

fn serve(mut stream: TcpStream, app: &Mutex<App>, sessions: &Sessions) -> Option<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
    stream.set_write_timeout(Some(Duration::from_secs(30))).ok()?;
    let mut input = BufReader::new(stream.try_clone().ok()?).take(16_384);
    let (mut first, mut size) = (String::new(), 0);
    input.read_line(&mut first).ok()?;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line.trim().is_empty() {
            break;
        }
        if let Some((_, n)) = line.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("content-length")) {
            size = n.trim().parse::<usize>().ok().filter(|n| *n <= 4096)?;
        }
    }
    let mut body = vec![0; size];
    input.read_exact(&mut body).ok()?;
    let body: Value = serde_json::from_slice(&body).unwrap_or_default();
    let json = |v: Value| ("200 OK", "application/json", v.to_string().into_bytes());
    let (status, kind, out) = match first.split(' ').take(2).collect::<Vec<_>>()[..] {
        ["GET", "/"] => ("200 OK", "text/html; charset=utf-8", crate::PAGE.as_bytes().to_vec()),
        ["POST", "/api/entrar"] => json(enter(app, sessions, &body).unwrap_or_else(|e| json!({ "error": e }))),
        ["POST", "/api/mirar"] => json(look(app, sessions, &body).unwrap_or_else(|| json!({ "out": true }))),
        _ => ("404 Not Found", "text/plain", vec![]),
    };
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n", out.len()).ok()?;
    stream.write_all(&out).ok()
}

fn enter(app: &Mutex<App>, sessions: &Sessions, body: &Value) -> Res<Value> {
    static FAILED: Mutex<(u32, Option<Instant>)> = Mutex::new((0, None));
    let mut failed = FAILED.lock().unwrap_or_else(|e| e.into_inner()); // de a uno, para que no sirva probar claves en paralelo
    if failed.1.is_some_and(|until| Instant::now() < until) {
        return Err("Demasiados intentos. Espera 15 minutos".into());
    }
    let user = app.lock().unwrap_or_else(|e| e.into_inner()).phone_user(&body["user"]);
    let hash = user["password"].as_str().unwrap_or_default();
    // La clave se comprueba sin retener la app: la caja del salón no espera.
    if !datos::check_password(hash, body["password"].as_str().unwrap_or_default()) {
        failed.0 += 1;
        if failed.0 >= 10 {
            *failed = (0, Some(Instant::now() + Duration::from_secs(900)));
        }
        std::thread::sleep(Duration::from_secs(1));
        return Err("Usuario o contraseña incorrectos. Solo entra un administrador".into());
    }
    if user["factory"] == true {
        return Err("Primero cambia la clave 1234 en el PC del salón".into());
    }
    *failed = (0, None);
    let token = datos::hex(&datos::random::<32>());
    sessions.lock().unwrap_or_else(|e| e.into_inner()).push((token.clone(), user["username"].clone(), hash.into()));
    Ok(json!({ "token": token }))
}

fn look(app: &Mutex<App>, sessions: &Sessions, body: &Value) -> Option<Value> {
    let (_, name, hash) = sessions.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|s| body["token"] == s.0)?.clone();
    let app = app.lock().unwrap_or_else(|e| e.into_inner());
    let user = app.phone_user(&name);
    (user["password"] == hash).then(|| app.phone_view(&user["id"], &body["seen"]))
}

const TUNNEL: &str = "https://github.com/cloudflare/cloudflared/releases/download/2026.12.2/cloudflared-windows-amd64.exe";
/// Huella publicada por Cloudflare: cualquier otro archivo se rechaza.
const TUNNEL_SHA256: &str = "6957105acaf646bd45a85f651057bde93738a7124dc41d6324f8abfe530a7264";
/// Nombre propio, para cerrar este túnel y ningún otro.
const PROGRAM: &str = if cfg!(feature = "prueba") { "7oriente-link-prueba.exe" } else { "7oriente-link.exe" };
/// El último link. Mientras exista, está activado.
const SAVED: &str = "celular.txt";
const NO_WINDOW: u32 = 0x0800_0000;

static DIR: OnceLock<PathBuf> = OnceLock::new();
/// `busy`, `url` o `error`; vacío si está apagado.
static LINK: Mutex<Value> = Mutex::new(Value::Null);

fn link() -> std::sync::MutexGuard<'static, Value> {
    LINK.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn status() -> Value {
    link().clone()
}

/// En segundo plano: la primera vez baja 56 MB y la caja no puede esperar.
pub fn turn_on() {
    let mut now = link();
    if now["busy"] == true {
        return;
    }
    *now = json!({ "busy": true });
    std::thread::spawn(|| {
        let result = open_tunnel();
        let mut now = link();
        if now["busy"] == true {
            *now = result.map_or_else(|e| json!({ "error": e }), |url| json!({ "url": url }));
        } else {
            close(); // lo apagaron mientras se abría
        }
    });
}

pub fn turn_off() {
    let mut now = link();
    *now = Value::Null;
    close();
}

fn close() {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("taskkill").args(["/F", "/IM", PROGRAM]).creation_flags(NO_WINDOW).output(); // puede no estar abierto
    if let Some(dir) = DIR.get() {
        let _ = std::fs::remove_file(dir.join(SAVED)); // puede no existir
    }
}

fn answers(url: &str) -> bool {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).build().into();
    agent.get(url).call().is_ok()
}

fn open_tunnel() -> Res<String> {
    use std::os::windows::process::CommandExt;
    let dir = DIR.get().ok_or("La app no pudo preparar el acceso desde el celular")?;
    // El túnel sigue abierto al cerrar la app, así el mismo link sirve hasta que se apague el equipo.
    if let Some(url) = std::fs::read_to_string(dir.join(SAVED)).ok().filter(|u| answers(u)) {
        return Ok(url);
    }
    close();
    let exe = dir.join(PROGRAM);
    let genuine = |b: &[u8]| datos::hex(ring::digest::digest(&ring::digest::SHA256, b).as_ref()) == TUNNEL_SHA256;
    if !std::fs::read(&exe).is_ok_and(|b| genuine(&b)) {
        let program = crate::actualizar::get(TUNNEL, 100 << 20).map_err(|e| format!("No se pudo bajar el programa del link. Revisa internet. {e}"))?;
        if !genuine(&program) {
            return Err("El programa del link llegó alterado y se descartó".into());
        }
        std::fs::write(&exe, program).map_err(|e| e.to_string())?;
    }
    let said = dir.join("celular.log");
    let file = std::fs::File::create(&said).map_err(|e| e.to_string())?;
    let mut child = std::process::Command::new(&exe)
        .args(["tunnel", "--no-autoupdate", "--url", &format!("http://127.0.0.1:{}", port())])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(file)
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Windows no dejó abrir el programa del link: {e}"))?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(90) && matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_secs(1));
        let text = std::fs::read_to_string(&said).unwrap_or_default();
        // Consultar el link antes de que exista deja a Windows recordando que no existe.
        let Some(url) = text.split_whitespace().find(|w| w.starts_with("https://") && w.ends_with(".trycloudflare.com")).filter(|_| text.contains("Registered tunnel connection")) else { continue };
        std::thread::sleep(Duration::from_secs(4));
        if answers(url) {
            std::fs::write(dir.join(SAVED), url).map_err(|e| e.to_string())?;
            return Ok(url.into());
        }
    }
    close();
    Err("No se pudo crear el link. Revisa internet y vuelve a intentar".into())
}
