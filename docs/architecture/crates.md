# Contracts between the crates

This document tells what each crate promises, and what it must not do. The table of tasks is in the [development guide](../development/guide.md).

## Dependencies
A crate uses only the crates below it. `cargo` refuses a cycle.

| Crate | Uses |
|---|---|
| `aegis-core` | none |
| `aegis-security`, `aegis-platform`, `aegis-rules`, `aegis-storage` | `aegis-core` |
| `aegis-scanner`, `aegis-cleaner` | `aegis-core`, `aegis-platform` |
| `aegis-analyzer` | `aegis-core`, `aegis-scanner` |
| `aegis-providers` | `aegis-analyzer`, `aegis-cleaner`, `aegis-platform`, `aegis-scanner` |
| `aegis-application` | all the crates above |
| `apps/desktop` | `aegis-application` for the use cases. It uses the other crates only for their types and for small reads. |

## Contracts
| Crate | It promises | It must not |
|---|---|---|
| `aegis-security` | An answer for a path: allowed or denied. | Change a file. |
| `aegis-scanner` | Entries where a folder comes before its contents. The ids increase. `changes` returns an error when it cannot know all the changes. | Follow a link. Change a file. |
| `aegis-analyzer` | A tree with totals that agree with its entries. `refresh` keeps the ids of the entries that stay. | Decide if an item is safe to clean. |
| `aegis-rules` | A catalog that is valid. Each rule has examples that the tests check. | Read the disk. |
| `aegis-cleaner` | Work only below the folder that it gets, with the identity that it gets. An `Outcome` tells what really changed. | Decide if a location can be cleaned. |
| `aegis-storage` | The log of each operation, with typed states. | Authorize an operation. |
| `aegis-application` | The order of the checks: plan, confirmation, second check, log, operation. | Show text to the user. |
| `apps/desktop` | Texts, and an explicit confirmation of the user. | Decide if an operation is safe. |

## Errors
- The crates below `aegis-application` return `std::io::Error` or their own type.
- `aegis-application` returns `AppError`. Each value has a code. Some values also have a technical detail.
- A command of the desktop application sends `{ "code": "...", "detail": "..." }`.
- `apps/desktop/src/i18n.ts` has one text for each code, in each language. To add an error, add the value to `AppError` and the text to `errors`.
- Never compare the text of an error. Compare its code.

## States
`PlanStatus`, `OpStatus` and `Phase` are in `aegis-core`. The database holds their text. An unknown text is an error, because a newer version of Aegis wrote it.

## Scan
`aegis_application::scan::run` does one scan. These steps occur in this order:
1. It saves the position of the NTFS journal.
2. It reads the location. It reads only the folders that changed when the tree of the last scan is in memory and the journal is complete. In all other cases it reads everything.
3. It opens the files of the findings of 50 MiB or more, to count their hard links.
4. It returns the tree, the summary, and the data for the next scan.

After a cancel there is no data for the next scan, because the tree is not complete. Thus the next scan reads everything.
