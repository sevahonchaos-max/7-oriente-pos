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
