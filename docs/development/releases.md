# Releases y auto-actualizacion

| Canal  | Tag             | Release GitHub | Feed que consulta la app |
|--------|-----------------|----------------|--------------------------|
| alpha  | `v1.2.0-alpha.N`| prerelease     | release `updates-alpha`  |
| beta   | `v1.2.0-beta.N` | prerelease     | release `updates-beta`   |
| stable | `v1.2.0`        | release normal | `releases/latest/download/latest.json` |

## Publicar
Con ramas protegidas el tag se crea DESPUES del merge, sobre la rama destino (develop para alpha/beta, master para stable):
```
git switch -c release/v0.2.0-beta.1
node scripts/release/bump.mjs 0.2.0-beta.1   # solo edita versiones
git commit -am "chore(release): v0.2.0-beta.1" && git push -u origin HEAD
# PR -> merge (merge commit o squash) -> luego:
git switch develop && git pull
git tag v0.2.0-beta.1 && git push origin v0.2.0-beta.1   # dispara release.yml
```
Genera: instalador NSIS + zip portable (Windows), AppImage + deb + rpm (Linux), `.sig` y `latest.json`.

## Configuracion unica en GitHub
1. Secret `TAURI_SIGNING_PRIVATE_KEY`: contenido de `~/.tauri/aegis.key`. (Si la clave tiene password: `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.)
2. Settings > Actions > General > Workflow permissions: Read and write.
3. Repo debe llamarse como la constante `REPO` en `apps/desktop/src-tauri/src/main.rs`.

## Auto-actualizacion
Al abrir, la app llama `check_update(canal)`. El canal por defecto sale de la version instalada y se puede cambiar en la UI. Si hay version nueva, la app la instala sola: descarga, verifica la firma, instala y reinicia. El ajuste `update_tried` guarda la version antes de instalar. Si el instalador falla, la app no repite esa version al abrir: el usuario la instala desde Configuracion.
La clave privada NO esta en el repo; perderla impide actualizar las instalaciones existentes.
