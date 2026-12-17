# Releases y auto-actualizacion

| Canal  | Tag             | Release GitHub | Feed que consulta la app |
|--------|-----------------|----------------|--------------------------|
| alpha  | `v1.2.0-alpha.N`| prerelease     | release `updates-alpha`  |
| beta   | `v1.2.0-beta.N` | prerelease     | release `updates-beta`   |
| stable | `v1.2.0`        | release normal | `releases/latest/download/latest.json` |

## Publicar
```
node scripts/release/bump.mjs 0.2.0-beta.1   # sube version, commit y tag
git push origin master v0.2.0-beta.1           # dispara .github/workflows/release.yml
```
Genera: instalador NSIS + zip portable (Windows), AppImage + deb (Linux), `.sig` y `latest.json`.

## Configuracion unica en GitHub
1. Secret `TAURI_SIGNING_PRIVATE_KEY`: contenido de `~/.tauri/aegis.key`. (Si la clave tiene password: `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.)
2. Settings > Actions > General > Workflow permissions: Read and write.
3. Repo debe llamarse como la constante `REPO` en `apps/desktop/src-tauri/src/main.rs`.

## Auto-actualizacion
Al abrir, la app llama `check_update(canal)`. El canal por defecto sale de la version instalada y se puede cambiar en la UI. Si hay version nueva ofrece "Instalar y reiniciar" (descarga, verifica firma, instala, reinicia).
La clave privada NO esta en el repo; perderla impide actualizar las instalaciones existentes.
