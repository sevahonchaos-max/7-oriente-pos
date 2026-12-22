// Paquete de actualización: firma en hexadecimal, versión y programa. La clave privada nunca sale de este PC.
import { sign } from "node:crypto";
import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

export function pack(exe, version, key = readFileSync(join(homedir(), ".7oriente", "clave-privada.pem"))) {
  const signed = Buffer.concat([Buffer.from(version + "\n"), exe]);
  return Buffer.concat([Buffer.from(sign("sha256", signed, key).toString("hex") + "\n"), signed]);
}
