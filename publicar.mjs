// Prueba, compila, firma y publica una versión. Uso: node publicar.mjs "qué cambió"
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync, copyFileSync, rmSync } from "node:fs";
import { homedir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { pack } from "./app/firmar.mjs";

const what = process.argv[2];
if (!what) throw new Error("Falta decir qué cambió");
const here = dirname(fileURLToPath(import.meta.url)), app = join(here, "app"), out = join(here, "salida");
const cargo = join(homedir(), ".cargo", "bin", "cargo.exe");
const run = (cmd, args, cwd = here, env = {}) => execFileSync(cmd, args, { cwd, stdio: ["ignore", "inherit", "inherit"], env: { ...process.env, ...env } });
const read = (cmd, args) => execFileSync(cmd, args, { cwd: here }).toString().trim();
const repo = read("gh", ["api", "user", "--jq", ".login"]) + "/7-oriente-pos";

// La lógica debe seguir dando lo mismo que la grabada, y el turno completo debe pasar. Si algo falla, no se publica nada.
run("node", ["prueba-logica.mjs"], app);
run(cargo, ["build", "--profile", "prueba", "--features", "prueba"], app);
run("node", ["prueba.mjs"], app);

const version = new Date().toLocaleString("sv-SE").slice(0, 16).replace(/[- ]/g, ".").replace(":", "");
run(cargo, ["build", "--release"], app, { VERSION_7O: version, REPO_7O: repo });
rmSync(out, { recursive: true, force: true }); mkdirSync(out);
const exe = join(out, "7-Oriente-POS.exe"), update = join(out, "7oriente.update"), number = join(out, "version.txt");
copyFileSync(join(app, "target", "release", "7oriente.exe"), exe);
writeFileSync(update, pack(readFileSync(exe), version));
writeFileSync(number, version + "\n");

run("git", ["add", "-A"]);
if (read("git", ["status", "--porcelain"])) run("git", ["commit", "-q", "-m", what]);
run("git", ["push", "-q", "origin", "HEAD"]);
run("gh", ["release", "create", "v" + version, exe, update, number, "--repo", repo, "--title", version, "--notes", what]);
console.log("Publicada la versión " + version + " en https://github.com/" + repo + "/releases/latest");
