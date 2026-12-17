# Development guide

## Prepare
- Install Rust (the version in `rust-toolchain.toml`), Node.js 22 and pnpm 10.
- Linux: install `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev` and `patchelf`.

```
cd apps/desktop && pnpm install --frozen-lockfile
pnpm tauri dev
```

## Structure
| Crate | Task |
|-------|------|
| `aegis-core` | Shared types: safety classes, identities, errors. |
| `aegis-security` | The deny rules. No other crate decides if a path is safe to remove. |
| `aegis-platform` | Windows and Linux calls behind the `Platform` trait. |
| `aegis-scanner` | Parallel scan. It does not follow links. |
| `aegis-analyzer` | The tree of a scan, queries and treemap data. |
| `aegis-rules` | The versioned rule catalog (TOML in `rules/`). |
| `aegis-cleaner` | Quarantine, restore and deletion. |
| `aegis-providers` | Trash, Docker and duplicates. |
| `aegis-storage` | SQLite and migrations. |
| `aegis-application` | The use cases that join the crates. |
| `apps/desktop` | Tauri 2 shell and React UI. |

## Rules
The catalog is data, not code. Add a rule in `rules/`, with `examples` and `counter_examples`. The tests check that the rule matches the examples and does not match the counter examples. Increase the `version` of a rule when you change what it matches.

## Database
Add a migration as a new file in `crates/aegis-storage/migrations/`. Add it to `MIGRATIONS`. Never edit a migration that was released. Aegis applies the missing migrations when it opens the database.

## Test
```
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cd apps/desktop && pnpm build
```
CI runs the same commands on Windows and Linux. Security tests are in `aegis-security` and `aegis-application` (`cleanup`). A change to a deny rule needs a test.

## Language
Write code comments, commit messages and documents in ASD-STE100 English. The UI has English as the base language. Add every new text to both languages in `apps/desktop/src/i18n.ts`.

## Release
See [releases.md](releases.md).
