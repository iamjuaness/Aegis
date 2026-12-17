// Uso: node scripts/release/bump.mjs 0.2.0-beta.1
// Actualiza version en Cargo.toml, tauri.conf.json y package.json. No hace commit ni tag:
// el tag se crea sobre la rama destino DESPUES del merge del PR.
import { readFileSync, writeFileSync } from "node:fs";
import { execSync } from "node:child_process";

const v = process.argv[2];
if (!/^\d+\.\d+\.\d+(-(alpha|beta)\.\d+)?$/.test(v ?? "")) {
  console.error("Version invalida. Ej: 1.0.0, 1.1.0-beta.2, 1.1.0-alpha.1");
  process.exit(1);
}
const edit = (f, fn) => writeFileSync(f, fn(readFileSync(f, "utf8")));
edit("Cargo.toml", (s) => s.replace(/^version = ".*"$/m, `version = "${v}"`));
for (const f of ["apps/desktop/package.json", "apps/desktop/src-tauri/tauri.conf.json"])
  edit(f, (s) => s.replace(/"version": ".*?"/, `"version": "${v}"`));
execSync("cargo update --workspace", { stdio: "inherit" });
console.log(`Version ${v} aplicada. Siguiente: commit, push, PR; tras el merge: git tag v${v} && git push origin v${v}`);
