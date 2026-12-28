//! 7 Oriente POS: ventana, datos y actualizaciones. La pantalla es `interfaz.html`.
#![windows_subsystem = "windows"]

mod actualizar;
mod api;
mod datos;
mod imprimir;
#[path = "../../referencia/rust/logica-rs/src/port.rs"]
#[allow(dead_code)] // `dispatch` y `bill` son la entrada de la comparación con el original
mod logica;
mod celular;
mod clasica;
mod permisos;
mod torneos;
mod vieja;
#[cfg(test)]
mod pruebas;

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::IconExtWindows;
use tao::window::{Icon, WindowBuilder};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MessageBoxW};
use wry::http::{Request, Response};
use wry::{WebContext, WebViewBuilder, WebViewBuilderExtWindows};

pub type Res<T> = Result<T, String>;
pub const VERSION: &str = env!("VERSION_7O");

/// Versión ya descargada, a la espera de que se vuelva a abrir la app.
pub static READY: OnceLock<String> = OnceLock::new();

const PAGE: &str = include_str!("../interfaz.html");
/// Las opciones propias de wry.
const BROWSER: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn tell(text: &str) {
    let (text, title) = (wide(text), wide("7 Oriente POS"));
    // SAFETY: ambos textos terminan en cero y viven hasta que la ventana se cierra.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONWARNING) };
}

/// Dos ventanas a la vez se pisarían los datos. El aviso dura lo que dure el proceso.
fn already_open() -> bool {
    let name = wide(if cfg!(feature = "prueba") { "7OrientePOS-prueba" } else { "7OrientePOS" });
    // SAFETY: `name` termina en cero y vive durante la llamada; el identificador lo libera Windows al salir.
    unsafe { !CreateMutexW(std::ptr::null(), 0, name.as_ptr()).is_null() && GetLastError() == ERROR_ALREADY_EXISTS }
}

fn write_log(dir: &Path, text: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("actualizaciones.log")) {
        let _ = writeln!(f, "{}  {text}", chrono::Local::now().format("%Y-%m-%d %H:%M")); // sin registro, la app sigue igual
    }
}

fn main() {
    if let Err(e) = start() {
        tell(&format!("No se pudo abrir 7 Oriente.\n\n{e}"));
        std::process::exit(1);
    }
}

fn start() -> Res<()> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("carpeta desconocida")?.join("datos");
    std::fs::create_dir_all(&dir).map_err(|e| format!("No se puede escribir en esta carpeta: {e}"))?;
    if already_open() {
        tell("7 Oriente ya está abierto en este equipo.");
        return Ok(());
    }
    match actualizar::install(&dir, &exe) {
        Ok(false) => {}
        Ok(true) => {
            write_log(&dir, &format!("Se instaló una versión nueva sobre la {VERSION}"));
            return relaunch(&exe);
        }
        Err(e) => write_log(&dir, &format!("Actualización descartada: {e}")),
    }

    let downloads = if cfg!(feature = "prueba") {
        dir.clone()
    } else {
        std::env::var_os("USERPROFILE").map_or(dir.clone(), |p| PathBuf::from(p).join("Downloads"))
    };
    let app = Arc::new(Mutex::new(api::App::open(&dir, downloads)?));
    if let Err(e) = celular::listen(app.clone(), &dir) {
        write_log(&dir, &format!("No se podrá mirar desde el celular: {e}"));
    }

    let events = EventLoopBuilder::<String>::with_user_event().build();
    let icon = Icon::from_resource(1, None).ok();
    let window = WindowBuilder::new()
        .with_title("7 Oriente POS")
        .with_window_icon(icon)
        .with_maximized(!cfg!(feature = "prueba"));
    #[cfg(feature = "prueba")]
    let window = window
        .with_position(tao::dpi::PhysicalPosition::new(-4000, 0))
        .with_inner_size(tao::dpi::PhysicalSize::new(1440, 900));
    let window = window.build(&events).map_err(|e| e.to_string())?;

    let mut args = BROWSER.to_owned();
    if cfg!(feature = "prueba") {
        args += &format!(
            " --remote-debugging-port={} --disable-backgrounding-occluded-windows",
            std::env::var("PUERTO_7O").unwrap_or_default()
        );
    }
    let mut context = WebContext::new(Some(dir.join("pantalla")));
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("app".into(), move |_, request: Request<Vec<u8>>| {
            let reply = |kind: &str, body: Cow<'static, [u8]>| {
                Response::builder()
                    .header("Content-Type", kind)
                    .header("Cache-Control", "no-store")
                    .body(body)
                    .unwrap_or_default()
            };
            match request.uri().path().strip_prefix("/api/") {
                Some(path) => {
                    let body = serde_json::from_slice(request.body()).unwrap_or_default();
                    reply(
                        "application/json",
                        app.lock().unwrap_or_else(|e| e.into_inner()).handle(path, &body).to_string().into_bytes().into(),
                    )
                }
                None if request.uri().path() == "/logo.bmp" => reply("image/bmp", imprimir::LOGO.into()),
                None if request.uri().path() == "/redes.bmp" => reply("image/bmp", imprimir::SOCIAL.into()),
                None => reply("text/html; charset=utf-8", PAGE.as_bytes().into()),
            }
        })
        .with_additional_browser_args(args)
        .with_navigation_handler(|url| url.starts_with("http://app.localhost/") || url.starts_with("app://") || cfg!(feature = "prueba") && url.starts_with("http://127.0.0.1:"))
        .with_devtools(cfg!(feature = "prueba"))
        .with_url("app://localhost/")
        .build(&window)
        .map_err(|e| format!("Falta el componente WebView2 de Microsoft. Instálalo desde https://go.microsoft.com/fwlink/p/?LinkId=2124703\n\n{e}"))?;

    let proxy = events.create_proxy();
    std::thread::spawn(move || {
        let base = if cfg!(feature = "prueba") {
            std::env::var("ORIGEN_7O").unwrap_or_default()
        } else {
            format!("https://github.com/{}/releases/latest/download/", env!("REPO_7O"))
        };
        if base.is_empty() {
            return;
        }
        match actualizar::download(&dir, &base) {
            Ok(Some(version)) => {
                write_log(&dir, &format!("Descargada la versión {version}"));
                let _ = READY.set(version.clone()); // hay una sola descarga por apertura
                let _ = proxy.send_event(version); // si la ventana ya se cerró, se instala al volver a abrir
            }
            Ok(None) => {}
            Err(e) => write_log(&dir, &format!("Sin actualizar: {e}")),
        }
    });

    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _keep = (&window, &context);
        match event {
            Event::UserEvent(version) => drop(view.evaluate_script(&format!("window.updateReady({version:?})"))),
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            _ => {}
        }
    })
}

/// Abre la versión recién instalada. Espera a que esta termine, porque solo puede haber una abierta.
fn relaunch(exe: &Path) -> Res<()> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("cmd")
        .raw_arg(format!("/c ping -n 2 127.0.0.1 >nul & start \"\" \"{}\"", exe.display()))
        .creation_flags(NO_WINDOW)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}
