# Disentangling analysis and audit, 2026-12-04

Read only (state origin/main `c1ad8a9`), nothing changed. Frame: `docs/entscheidungen.md` (photos as link,
stage 2 via download link, storage in the database, 7-day deletion period) – none of these decisions is
challenged. The code is tidy overall: no `#[ignore]` tests, no `dead_code`, no TODOs, a
single `sleep` (`src/versand.rs:865`, polling interval of the send loop, intentional).

## Findings

| # | Kind | Place | Finding | Proposal |
|---|---|---|---|---|
| 1 | Copy (hidden coupling) | `src/benutzer.rs:119` `sha`, `src/mcp.rs:465` `sha`, `src/oauth.rs:50` `hash`, `src/versand.rs:434` `hex` | Four ways to „SHA-256 as lowercase hex“; `oauth::hash` builds the hex itself again, the others call `versand::hex` – user and MCP depend on the send module for it. | One helper (`sha256_hex(&[u8])`) in a small module; the three copies go. |
| 2 | Copy, behaviour drifting | `src/mailer.rs:153` `escape`, `src/oauth.rs:457` `esc`, `src/fotos.rs:170`, `src/versand.rs:534` | Four HTML escapes: oauth masks `'`, mailer does not; fotos/mailer `"` and `>`, versand only `&` and `<` (in the notice box). New place = new variant. | One `html_escape` with the full character set (`& < > " '`), all places use it. Only visible change: `'` is masked in the mailer and the notice box. |
| 3 | Pass-through / dead parameter | `src/verwaltung.rs:30` `routes(app)` with `let _ = app;`; `src/oauth.rs:57` `naive()` = `t.naive_utc()` | `app` is never used, the call `src/web.rs:183` passes it through anyway; `naive` is a one-line wrapper. | Remove the parameter, replace `naive` by `naive_utc()`. |
| 4 | Documentation gap relative to the ADR | `docs/konzept/technisches-konzept.md` (sections 2 and 3) | Not a word on stage 2: table `fotos`, public route `/fotos/<random>.jpg`, `NEWSLETTER_FOTO_QUELLEN`, 15 MB limit, 7-day deletion (only in `entscheidungen.md`). The concept is the basis for acceptance. | Add photos to the sections data model, operation, security, refer to the ADR. |
| 5 | Time helpers scattered (minor) | `src/store.rs:349` `millis`, `src/mcp.rs:471` `zeit_de` | `zeit_de` is only in MCP; time zone fixed to Berlin vs. `import` with selectable zone. Not an error, only watch. | Later, if a third caller appears. |

Large files (maintainability, no card): `src/verwaltung.rs` 1396, `src/oauth.rs` 1152, `tests/e2e.rs` 2780 lines.
Change frequency since 20.11.: `tests/e2e.rs`, `README.md`, `tests/api.rs`, `src/web.rs` – expected for features in progress.

## Solutions and cards (at most 3, priority)

1. **Disentangle: one helper for SHA-256 hex and HTML escape** (findings 1, 2, 3). Benefit: one place instead of eight.
   Risk small. Test red first: unit test for `html_escape` (incl. `'`) and `sha256_hex` (known value), plus
   a mail test that `'` is masked in the notice box; then full `make test` and `make e2e`.
2. **Add photos (stage 2) to the concept** (finding 4). Documentation only, no risk; check: every statement read against
   `src/fotos.rs` and `entscheidungen.md`.
3. **Remove the dead parameter and wrapper** (finding 3, if not included in card 1). Risk small; check:
   `cargo clippy -D warnings`, full suite.
   Note: cards 1 and 3 can be implemented together if Lino wants.
