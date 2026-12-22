// Fechas y montos fijos (diciembre de 2026: el 18 es viernes) contra el port en Rust.
// La comparación completa con el original: rust-anything diff referencia/rust/logica-rs
import { execFileSync } from "node:child_process";
import { homedir } from "node:os";
import { join } from "node:path";
execFileSync(join(homedir(), ".cargo", "bin", "cargo.exe"), ["test", "--quiet", "--features", "prueba"], { cwd: import.meta.dirname, stdio: "inherit" });
