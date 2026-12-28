//! Cuentas con fechas fijas: diciembre de 2026, el 18 es viernes.

use crate::logica::bill;
use chrono::{Local, NaiveDateTime, TimeZone};
use serde_json::{Value, json};

fn at(day: u32, time: &str) -> i64 {
    let when = NaiveDateTime::parse_from_str(&format!("2026-12-{day} {time}"), "%Y-%m-%d %H:%M:%S").unwrap();
    Local.from_local_datetime(&when).unwrap().timestamp_millis()
}

fn total(from: i64, to: i64, schedule: Value, mode: &str) -> i64 {
    let mut s = json!({ "active": true, "table_id": null, "percent": 20, "kind": "discount" });
    s.as_object_mut().unwrap().extend(schedule.as_object().unwrap().clone());
    let start = chrono::DateTime::from_timestamp_millis(from).unwrap().to_rfc3339();
    let table = json!({ "id": "t", "hourly_rate": 6000, "status": "active", "started_at": start, "accumulated_seconds": 0, "current_session_id": "s" });
    let state = json!({ "appSettings": { "rate_mode": mode }, "schedules": [s], "sessions": [{ "id": "s", "items": [] }] });
    bill(state, table, to as f64).unwrap()["grandTotal"].as_i64().unwrap()
}

#[test]
fn cada_tramo_a_su_tarifa() {
    let noon = json!({ "days_of_week": [5], "start_time": "12:00", "end_time": "17:00" });
    assert_eq!(total(at(18, "16:00:00"), at(18, "18:00:00"), noon.clone(), "split"), 4800 + 6000);
    assert_eq!(total(at(18, "16:00:00"), at(18, "18:00:00"), noon.clone(), "current"), 12000);
    // Múltiplos de $50: 18 min 14 s a $6.000 son $1.823, se cobran $1.800
    assert_eq!(total(at(19, "10:00:00"), at(19, "10:18:14"), noon.clone(), "split"), 1800);
    assert_eq!(total(at(19, "10:00:00"), at(19, "10:18:20"), noon, "split"), 1850);
}

#[test]
fn horario_que_cruza_medianoche() {
    let night = json!({ "days_of_week": [5], "start_time": "20:00", "end_time": "02:00", "kind": "surcharge" });
    assert_eq!(total(at(18, "23:00:00"), at(19, "03:00:00"), night.clone(), "split"), 3 * 7200 + 6000);
    assert_eq!(total(at(18, "00:00:00"), at(18, "01:00:00"), night, "split"), 6000);
}

#[test]
fn claves() {
    let stored = crate::datos::hash_password("mi clave");
    assert!(crate::datos::check_password(&stored, "mi clave") && !crate::datos::check_password(&stored, "otra"));
    assert!(!crate::datos::check_password("mi clave", "mi clave")); // una clave sin proteger nunca vale
}

/// Dibuja la boleta en un papel de 72 mm a 203 ppp y mira los puntos: nada se corta y el logo queda centrado.
#[test]
fn boleta_en_papel_termico() {
    use crate::imprimir::{Paper, draw};
    use windows_sys::Win32::Graphics::Gdi::*;
    let (w, h) = (576i32, 600i32);
    for (cols, social) in [(35usize, true), (32, true), (35, false)] {
        let rule = "=".repeat(cols);
        let cash = format!("Efectivo inicial{:>1$}", "$76.000", cols - 16);
        // SAFETY: `bits` apunta a w*h puntos de 32 bits hasta que se borra el mapa.
        let px: Vec<u32> = unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bits = std::ptr::null_mut();
            let map = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            let old = SelectObject(dc, map as _);
            PatBlt(dc, 0, 0, w, h, WHITENESS);
            draw(dc, &Paper { width: w, height: h, dpi: 203 }, &["27/12/2026 19:30", &rule, &cash], social);
            GdiFlush();
            let px = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize).iter().map(|p| p & 0xFF_FFFF).collect();
            SelectObject(dc, old);
            DeleteObject(map as _);
            DeleteDC(dc);
            px
        };
        let ink = |top: i32, bottom: i32| (0..w).filter(|x| (top..bottom).any(|y| px[(y * w + x) as usize] == 0)).collect::<Vec<_>>();
        // Fecha, logo y texto, con 2 mm (15 puntos) de margen a la izquierda.
        let step = if cols == 35 { 14 } else { 11 };
        let (logo_top, logo_end) = (58, 330);
        let (logo, text) = (ink(logo_top, logo_end), ink(350, 395));
        let (left, right) = (text[0], text[text.len() - 1]);
        assert!(!ink(0, 50).is_empty(), "falta la fecha arriba");
        assert!(left >= 15 && right < 15 + step * cols as i32 && right < w - 15, "texto de {left} a {right}");
        let centre = (logo[0] + logo[logo.len() - 1]) / 2;
        assert!((centre - 15 - step * cols as i32 / 2).abs() <= 4, "logo centrado en {centre}");
        let foot = ink(405, h); // las redes, bajo la última línea, enteras y centradas, o nada
        assert_eq!(!foot.is_empty(), social);
        if social {
            let (l, r) = (foot[0], foot[foot.len() - 1]);
            assert!(l >= 15 && r - l == 328 && ((l + r) / 2 - 15 - step * cols as i32 / 2).abs() <= 3, "redes de {l} a {r}");
        }
        let black = px[..(w * logo_end) as usize].iter().filter(|p| **p == 0).count();
        assert!(black * 100 < (306 * 267) * 30, "el logo sale como una mancha");
        assert!(px.iter().all(|p| *p == 0 || *p == 0xFF_FFFF), "hay grises");
        if let Ok(dir) = std::env::var("BOLETA_7O") {
            let mut out = format!("P5 {w} {h} 255\n").into_bytes();
            out.extend(px.iter().map(|p| *p as u8));
            std::fs::write(format!("{dir}/papel-{cols}-{social}.pgm"), out).unwrap();
        }
    }
}

#[test]
fn billetes_suman_el_efectivo() {
    let state = json!({ "currentCashRegisterId": null, "products": [] });
    let open = |cash: i64, detail: Value| {
        let args = [json!({ "initialCash": cash, "cashDetail": detail, "inventorySnapshot": [] })];
        crate::permisos::check(&state, &json!({ "id": "u", "role": "empleado" }), "openCashRegister", &args, 0)
    };
    assert!(open(9000, json!([{ "value": 1000, "count": 5 }, { "value": 2000, "count": 2 }])).is_ok());
    assert!(open(9000, json!([])).is_ok());
    assert!(open(9000, json!([{ "value": 1000, "count": 5 }])).is_err());
    assert!(open(3000, json!([{ "value": 3000, "count": 1 }])).is_err());
}
