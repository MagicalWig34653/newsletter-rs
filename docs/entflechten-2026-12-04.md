# Entflechten-Analyse und Audit, 2026-12-04

Nur gelesen (Stand origin/main `c1ad8a9`), nichts geändert. Rahmen: `docs/entscheidungen.md` (Fotos als Link,
Stufe 2 über Download-Link, Ablage in der Datenbank, 7 Tage Löschfrist) – keine dieser Entscheidungen wird
angegriffen. Der Code ist insgesamt aufgeräumt: keine `#[ignore]`-Tests, kein `dead_code`, keine TODOs, ein
einziges `sleep` (`src/versand.rs:865`, Abfrageintervall der Versandschleife, gewollt).

## Befunde

| # | Art | Stelle | Befund | Vorschlag |
|---|---|---|---|---|
| 1 | Kopie (versteckte Kopplung) | `src/benutzer.rs:119` `sha`, `src/mcp.rs:465` `sha`, `src/oauth.rs:50` `hash`, `src/versand.rs:434` `hex` | Vier Wege zu „SHA-256 als Kleinbuchstaben-Hex“; `oauth::hash` baut das Hex nochmal selbst, die anderen rufen `versand::hex` – Benutzer und MCP hängen dafür am Versandmodul. | Ein Helfer (`sha256_hex(&[u8])`) in einem kleinen Modul; die drei Kopien entfallen. |
| 2 | Kopie, Verhalten driftet | `src/mailer.rs:153` `escape`, `src/oauth.rs:457` `esc`, `src/fotos.rs:170`, `src/versand.rs:534` | Vier HTML-Escapes: oauth maskiert `'`, mailer nicht; fotos/mailer `"` und `>`, versand nur `&` und `<` (im Hinweis-Kasten). Neue Stelle = neue Variante. | Ein `html_escape` mit vollem Zeichensatz (`& < > " '`), alle Stellen nutzen ihn. Sichtbare Änderung nur: `'` wird in Mailer und Hinweis-Kasten maskiert. |
| 3 | Durchreicher / toter Parameter | `src/verwaltung.rs:30` `routes(app)` mit `let _ = app;`; `src/oauth.rs:57` `naive()` = `t.naive_utc()` | `app` wird nie benutzt, der Aufruf `src/web.rs:183` reicht es trotzdem durch; `naive` ist ein Ein-Zeilen-Wrapper. | Parameter streichen, `naive` durch `naive_utc()` ersetzen. |
| 4 | Doku-Lücke zu ADR | `docs/konzept/technisches-konzept.md` (Abschnitte 2 und 3) | Kein Wort zu Stufe 2: Tabelle `fotos`, öffentliche Route `/fotos/<zufall>.jpg`, `NEWSLETTER_FOTO_QUELLEN`, 15-MB-Grenze, 7-Tage-Löschung (nur in `entscheidungen.md`). Das Konzept ist Abnahmegrundlage. | Abschnitte Datenmodell, Betrieb, Sicherheit um Fotos ergänzen, auf die ADR verweisen. |
| 5 | Zeit-Helfer verstreut (gering) | `src/store.rs:349` `millis`, `src/mcp.rs:471` `zeit_de` | `zeit_de` ist nur im MCP; Zeitzone fest Berlin vs. `import` mit wählbarer Zone. Kein Fehler, nur beobachten. | Später, falls ein dritter Aufrufer kommt. |

Große Dateien (Wartbarkeit, keine Karte): `src/verwaltung.rs` 1396, `src/oauth.rs` 1152, `tests/e2e.rs` 2780 Zeilen.
Änderungshäufung seit 20.11.: `tests/e2e.rs`, `README.md`, `tests/api.rs`, `src/web.rs` – erwartbar für laufende Funktionen.

## Lösungen und Karten (höchstens 3, Vorrang)

1. **Entflechten: ein Helfer für SHA-256-Hex und HTML-Escape** (Befunde 1, 2, 3). Nutzen: eine Stelle statt acht.
   Risiko klein. Test zuerst rot: Einheitentest für `html_escape` (inkl. `'`) und `sha256_hex` (bekannter Wert), dazu
   Mail-Test, dass `'` im Hinweis-Kasten maskiert ist; danach volle `make test` und `make e2e`.
2. **Konzept um Fotos (Stufe 2) ergänzen** (Befund 4). Nur Doku, Risiko keines; Prüfung: jede Aussage gegen
   `src/fotos.rs` und `entscheidungen.md` gegengelesen.
3. **Toten Parameter und Wrapper entfernen** (Befund 3, falls nicht in Karte 1 enthalten). Risiko klein; Prüfung:
   `cargo clippy -D warnings`, volle Suite.
   Hinweis: Karte 1 und 3 können zusammen umgesetzt werden, wenn Lino das will.
