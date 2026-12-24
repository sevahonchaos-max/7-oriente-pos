//! Torneos: arma el cuadro, anota resultados y saca los puestos. La pantalla solo lo dibuja.
//!
//! Cada partido dice de dónde vienen sus dos jugadores (`from`): un inscrito, o quien ganó o perdió
//! otro partido anterior. Con eso basta para rellenar el cuadro entero después de cada resultado.

use crate::Res;
use crate::logica::{Env, Reply, log};
use serde_json::{Map, Value, json};

pub const ACTIONS: [&str; 5] = ["createTournament", "scoreMatch", "clearMatch", "placeMatch", "closeTournament"];

/// Puesto vacío del cuadro: quien lo enfrenta pasa sin jugar.
const BYE: i64 = -1;

fn game(side: &str, round: usize, a: Value, b: Value) -> Value {
    json!({ "side": side, "round": round, "from": [a, b], "players": [null, null], "score": null, "table": null })
}

/// Partidos en orden: ninguno depende de uno posterior.
/// side: W cuadro principal, L perdedores, F gran final, T tercer lugar, R todos contra todos.
fn build(format: &str, n: usize, third: bool) -> Vec<Value> {
    let mut all: Vec<Value> = vec![];
    if format == "round" {
        let m = n + n % 2;
        for r in 0..m - 1 {
            for i in 0..m / 2 {
                let (a, b) = ((r + i) % (m - 1), if i == 0 { m - 1 } else { (m - 1 - i + r) % (m - 1) });
                if a < n && b < n {
                    all.push(game("R", r + 1, json!({ "seed": a }), json!({ "seed": b })));
                }
            }
        }
        return all;
    }

    // El 1 y el 2 solo se cruzan en la final, y los puestos vacíos les tocan a los primeros.
    let size = n.next_power_of_two();
    let mut order = vec![0];
    while order.len() < size {
        let top = order.len() * 2 - 1;
        order = order.iter().flat_map(|p| [*p, top - p]).collect();
    }
    let mut add = |side: &str, round: usize, a: Value, b: Value| {
        all.push(game(side, round, a, b));
        all.len() - 1
    };
    let win = |i: usize| json!({ "win": i });
    let lose = |i: usize| json!({ "lose": i });
    let mut rounds = vec![order.chunks(2).map(|p| add("W", 1, json!({ "seed": p[0] }), json!({ "seed": p[1] }))).collect::<Vec<_>>()];
    while rounds[rounds.len() - 1].len() > 1 {
        let round = rounds.len() + 1;
        let next = rounds[round - 2].chunks(2).map(|p| add("W", round, win(p[0]), win(p[1]))).collect();
        rounds.push(next);
    }
    let last = rounds[rounds.len() - 1][0];

    if format == "single" {
        if third && rounds.len() > 1 {
            let semis = &rounds[rounds.len() - 2];
            add("T", rounds.len(), lose(semis[0]), lose(semis[1]));
        }
        return all;
    }

    // Perdedores: se alternan una ronda entre ellos y otra contra los que van cayendo del principal,
    // que entran en orden inverso una vez sí y otra no para no repetir rivales.
    let mut from_below = lose(last);
    if rounds.len() > 1 {
        let mut round = 1;
        let mut alive: Vec<usize> = rounds[0].chunks(2).map(|p| add("L", 1, lose(p[0]), lose(p[1]))).collect();
        for (r, fallen) in rounds.iter().enumerate().skip(1) {
            let mut fallen = fallen.clone();
            if r % 2 == 1 {
                fallen.reverse();
            }
            round += 1;
            alive = alive.iter().zip(&fallen).map(|(a, b)| add("L", round, win(*a), lose(*b))).collect();
            if alive.len() > 1 {
                round += 1;
                alive = alive.chunks(2).map(|p| add("L", round, win(p[0]), win(p[1]))).collect();
            }
        }
        from_below = win(alive[0]);
    }
    let grand = add("F", 1, win(last), from_below);
    // Quien llega invicto tiene que perder dos veces: solo se juega si pierde la primera.
    add("F", 2, json!({ "again": grand }), json!({ "again": grand }));
    all
}

/// (ganador, perdedor), si ya se sabe.
fn outcome(m: &Value) -> Option<(i64, i64)> {
    let (a, b) = (m["players"][0].as_i64()?, m["players"][1].as_i64()?);
    if b == BYE {
        return Some((a, BYE));
    }
    if a == BYE {
        return Some((b, BYE));
    }
    let (x, y) = (m["score"][0].as_i64()?, m["score"][1].as_i64()?);
    Some(if x > y { (a, b) } else { (b, a) })
}

/// Rellena quién juega cada partido, la tabla y el podio. Falla si un resultado ya anotado cambiaría de jugadores.
fn settle(t: &mut Value) -> Res<()> {
    let n = t["players"].as_array().map_or(0, Vec::len) as i64;
    let mut games = t["matches"].as_array().cloned().unwrap_or_default();
    for i in 0..games.len() {
        let players: Vec<Value> = (0..2)
            .map(|slot| {
                let from = &games[i]["from"][slot];
                let before = |key: &str| from[key].as_u64().map(|j| &games[j as usize]);
                if let Some(seed) = from["seed"].as_i64() {
                    json!(if seed < n { seed } else { BYE })
                } else if let Some(m) = before("win") {
                    json!(outcome(m).map(|o| o.0))
                } else if let Some(m) = before("lose") {
                    json!(outcome(m).map(|o| o.1))
                } else {
                    // Desempate de la gran final: los mismos dos, si ganó el que venía de perdedores
                    before("again").filter(|m| outcome(m).is_some_and(|o| m["players"][1] == o.0)).map_or(Value::Null, |m| m["players"][slot].clone())
                }
            })
            .collect();
        let players = Value::Array(players);
        if games[i]["players"] != players {
            if !games[i]["score"].is_null() {
                return Err("Ese resultado ya definió otro partido jugado. Borra primero el más reciente".into());
            }
            games[i]["players"] = players;
            games[i]["table"] = Value::Null;
        }
    }

    let last = |side: &str| games.iter().rev().find(|m| m["side"] == side).and_then(outcome);
    let mut podium: Vec<i64> = vec![];
    match t["format"].as_str() {
        Some("round") => {
            let mut rows: Vec<[i64; 5]> = (0..n).map(|p| [p, 0, 0, 0, 0]).collect(); // jugador, jugados, ganados, a favor, en contra
            for m in &games {
                if let Some((winner, _)) = outcome(m) {
                    for slot in 0..2 {
                        let p = m["players"][slot].as_i64().unwrap_or(0);
                        let row = &mut rows[p as usize];
                        row[1] += 1;
                        row[2] += i64::from(p == winner);
                        row[3] += m["score"][slot].as_i64().unwrap_or(0);
                        row[4] += m["score"][1 - slot].as_i64().unwrap_or(0);
                    }
                }
            }
            rows.sort_by_key(|r| (-r[2], r[4] - r[3], -r[3], r[0]));
            if games.iter().all(|m| outcome(m).is_some()) {
                podium = rows.iter().take(3).map(|r| r[0]).collect();
            }
            t["standings"] = json!(rows);
        }
        Some("double") => {
            let first = games.iter().find(|m| m["side"] == "F");
            let direct = first.and_then(|m| outcome(m).filter(|o| m["players"][0] == o.0));
            if let Some((a, b)) = direct.or_else(|| last("F")) {
                podium = vec![a, b];
                podium.extend(last("L").map(|o| o.1));
            }
        }
        _ => {
            let third = games.iter().find(|m| m["side"] == "T").map(outcome);
            if let (Some((a, b)), false) = (last("W"), third == Some(None)) {
                podium = vec![a, b];
                podium.extend(third.flatten().map(|o| o.0));
            }
        }
    }
    podium.retain(|p| *p != BYE);
    t["podium"] = json!(podium);
    t["matches"] = Value::Array(games);
    Ok(())
}

fn create(args: &[Value], env: &mut Env, now: &str, actor: &Value) -> Res<Value> {
    let p = args.first().unwrap_or(&Value::Null);
    let clean = |v: &Value, max: usize| v.as_str().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty() && s.chars().count() <= max);
    let name = clean(&p["name"], 40).ok_or("Ponle un nombre de hasta 40 letras")?;
    let format = p["format"].as_str().filter(|f| ["single", "double", "round"].contains(f)).ok_or("Elige un formato")?;
    let players: Vec<String> = p["players"].as_array().into_iter().flatten().map(|v| clean(v, 24)).collect::<Option<_>>().ok_or("Cada nombre puede tener hasta 24 letras")?;
    let max = if format == "round" { 16 } else { 64 };
    if players.len() < 2 || players.len() > max {
        return Err(format!("Este formato admite entre 2 y {max} jugadores"));
    }
    for (i, a) in players.iter().enumerate() {
        if players[..i].iter().any(|b| b.to_lowercase() == a.to_lowercase()) {
            return Err(format!("{a} está dos veces"));
        }
    }
    let mut t = json!({
        "id": (env.uid)(), "name": name, "format": format, "status": "open", "cancelled": false, "created_at": now, "created_by": actor, "closed_at": null,
        "matches": build(format, players.len(), p["third"] == true), "players": players
    });
    settle(&mut t)?;
    Ok(t)
}

/// Ejecuta una acción de torneos. Si falla, `state` queda como estaba.
pub fn run(state: &mut Value, action: &str, args: &[Value], env: &mut Env) -> Res<Reply> {
    let arg = |i: usize| args.get(i).unwrap_or(&Value::Null);
    let actor = args.last().cloned().unwrap_or_default();
    let now = chrono::DateTime::from_timestamp_millis(env.now).unwrap_or_default().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let list = state["tournaments"].as_array().map_or(&[][..], Vec::as_slice);

    if action == "createTournament" {
        let t = create(args, env, &now, &actor)?;
        let body = Map::from_iter([("id".into(), t["id"].clone())]);
        let text = format!("Torneo creado: {}, {} jugadores", t["name"].as_str().unwrap_or_default(), t["players"].as_array().map_or(0, Vec::len));
        state["tournaments"].as_array_mut().ok_or("Falta la lista de torneos")?.push(t);
        log(state, env, "tournament_create", text, &actor, false)?;
        return Ok(Reply { changed: true, body });
    }

    let at = list.iter().position(|t| t["id"] == *arg(0)).ok_or("Ese torneo ya no existe")?;
    let mut t = list[at].clone();
    if t["status"] != "open" {
        return Err("Ese torneo ya terminó".into());
    }
    let title = t["name"].as_str().unwrap_or_default().to_owned();
    let (kind, text) = if action == "closeTournament" {
        let cancel = arg(1) == &json!(true);
        let champion = t["podium"][0].as_u64().map(|p| t["players"][p as usize].as_str().unwrap_or_default().to_owned());
        t["status"] = json!("closed");
        t["cancelled"] = json!(cancel);
        t["closed_at"] = json!(now);
        match champion {
            _ if cancel => ("tournament_close", format!("Torneo cancelado: {title}")),
            Some(name) => ("tournament_close", format!("Torneo terminado: {title}, ganó {name}")),
            None => return Err("Todavía quedan partidos por jugar".into()),
        }
    } else {
        let i = arg(1).as_u64().filter(|i| (*i as usize) < t["matches"].as_array().map_or(0, Vec::len)).ok_or("Ese partido no existe")? as usize;
        let who = |slot: usize| t["matches"][i]["players"][slot].as_u64().map(|p| t["players"][p as usize].as_str().unwrap_or_default().to_owned());
        let (Some(a), Some(b)) = (who(0), who(1)) else {
            return Err("Ese partido todavía no tiene a sus dos jugadores".into());
        };
        match action {
            "scoreMatch" => {
                let points = |v: &Value| v.as_i64().filter(|n| (0..=99).contains(n)).ok_or("Ese marcador no es válido");
                let (x, y) = (points(arg(2))?, points(arg(3))?);
                if x == y {
                    return Err("No puede haber empate".into());
                }
                t["matches"][i]["score"] = json!([x, y]);
                settle(&mut t)?;
                ("tournament_score", format!("{title}: {a} {x}, {b} {y}"))
            }
            "clearMatch" => {
                t["matches"][i]["score"] = Value::Null;
                settle(&mut t)?;
                ("tournament_clear", format!("{title}: resultado borrado, {a} contra {b}"))
            }
            _ => {
                let table = if arg(2).is_null() { None } else { state["tables"].as_array().into_iter().flatten().find(|m| m["id"] == *arg(2)) };
                if table.is_none() && !arg(2).is_null() {
                    return Err("Esa mesa ya no existe".into());
                }
                let busy = |m: &Value| table.is_some_and(|x| m["table"] == x["id"]) && m["score"].is_null();
                if t["matches"].as_array().into_iter().flatten().enumerate().any(|(j, m)| j != i && busy(m)) {
                    return Err("Esa mesa ya tiene otro partido del torneo".into());
                }
                t["matches"][i]["table"] = arg(2).clone();
                let place = table.map_or("sin mesa".into(), |x| format!("en {}", x["name"].as_str().unwrap_or_default()));
                ("tournament_place", format!("{title}: {a} contra {b}, {place}"))
            }
        }
    };
    state["tournaments"][at] = t;
    log(state, env, kind, text, &actor, false)?;
    Ok(Reply { changed: true, body: Map::new() })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Juega todos los partidos en orden, con ganadores variados, y devuelve el torneo terminado.
    fn play(format: &str, n: usize, salt: usize) -> Value {
        let mut t = json!({ "format": format, "players": (0..n).map(|i| format!("J{i}")).collect::<Vec<_>>(), "matches": build(format, n, true) });
        settle(&mut t).unwrap();
        for i in 0..t["matches"].as_array().unwrap().len() {
            let ready = (0..2).all(|s| t["matches"][i]["players"][s].as_i64().is_some_and(|p| p >= 0));
            if ready {
                t["matches"][i]["score"] = if (i * 7 + salt).is_multiple_of(3) { json!([2, 5]) } else { json!([5, salt % 5]) };
                settle(&mut t).unwrap();
            }
        }
        t
    }

    #[test]
    fn todo_torneo_termina_bien() {
        for (format, lives) in [("single", 1), ("double", 2), ("round", 99)] {
            for n in 2..=(if lives == 99 { 16 } else { 64 }) {
                for salt in 0..6 {
                    let t = play(format, n, salt);
                    let played: Vec<_> = t["matches"].as_array().unwrap().iter().filter(|m| !m["score"].is_null()).collect();
                    let mut losses = vec![0; n];
                    for m in played.iter().filter(|m| m["side"] != "T") {
                        losses[outcome(m).unwrap().1 as usize] += 1;
                    }
                    let podium: Vec<usize> = t["podium"].as_array().unwrap().iter().map(|p| p.as_u64().unwrap() as usize).collect();
                    assert_eq!(podium.len(), n.min(3), "{format} de {n}");
                    assert!(podium.iter().enumerate().all(|(i, p)| !podium[..i].contains(p)));
                    match format {
                        "single" => assert_eq!(played.len(), n - 1 + usize::from(n >= 4)), // más el tercer lugar
                        "double" => assert!(played.len() == 2 * n - 2 || played.len() == 2 * n - 1, "doble de {n}: {}", played.len()),
                        _ => assert_eq!(played.len(), n * (n - 1) / 2),
                    }
                    if lives < 99 {
                        assert!(losses[podium[0]] < lives, "{format} de {n}: el campeón quedó eliminado");
                        assert!((0..n).all(|p| p == podium[0] || losses[p] == lives), "{format} de {n}: {losses:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn no_se_cambia_lo_que_ya_definio_otro_partido() {
        let mut t = play("single", 4, 1);
        t["matches"][0]["score"] = Value::Null;
        assert!(settle(&mut t).is_err());
        let mut t = play("single", 4, 1);
        t["matches"][2]["score"] = Value::Null; // la final sí se puede corregir
        settle(&mut t).unwrap();
        assert_eq!(t["podium"], json!([]));
    }
}
