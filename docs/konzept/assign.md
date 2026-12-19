# Anderem Kunden zuweisen (internes Bau-Konzept)

Karte 8466046A, Stand 19.12.2026. Intern: keine Freigabe durch Lino, gebaut wird direkt nach der Abnahme
(Lino 19.12.). Alle Entscheidungen sind getroffen. Bilder: Entwürfe mit erfundenen Beispieldaten.

## Ein Weg in der Oberfläche

1. Am Objekt **„Anderem Kunden zuweisen“** (Empfänger: ankreuzen, auch mehrere).
2. Zielkunde wählen (stillgelegte Kunden stehen nicht zur Wahl; aus ihnen heraus darf zugewiesen werden).
3. Vorschau: **Das geht mit**, **Das ändert sich**, **Schon vorhanden**, oder **Geht gerade nicht** mit Grund und
   nächstem Schritt.
4. **Zuweisen.** Hat sich seit der Vorschau etwas geändert, passiert nichts und die neue Vorschau erscheint.

Ein Dialog für alle Objektarten, keine eigene Seite „Zuweisen“, kein zweiter Knopf „verschieben“.

**Wer darf es:** nur wer alle Kunden verwaltet (`superadmin`); sonst fehlt der Knopf, Server und MCP antworten 403.
**Wie:** eine Transaktion, ganz oder gar nicht. **Protokoll:** je ein `audit_log`-Eintrag beim alten
(`assigned_out`) und beim neuen Kunden (`assigned_in`): wer, wann, Objektart, Anzahl, Oberfläche oder Assistent.
**Zurück:** derselbe Knopf beim neuen Kunden, außer nach einem Zusammenführen.

| Rechner | Handy |
|---|---|
| ![Empfänger auswählen](../bilder/assign-concept/z01-recipients-desktop.png) | ![Empfänger auswählen](../bilder/assign-concept/z01-recipients-phone.png) |
| ![Vorschau vor dem Zuweisen](../bilder/assign-concept/z03-preview-desktop.png) | ![Vorschau vor dem Zuweisen](../bilder/assign-concept/z03-preview-phone.png) |
| ![Fertig](../bilder/assign-concept/z04-done-desktop.png) | ![Fertig](../bilder/assign-concept/z04-done-phone.png) |
| ![Geht gerade nicht](../bilder/assign-concept/z05-blocked-desktop.png) | ![Geht gerade nicht](../bilder/assign-concept/z05-blocked-phone.png) |
| ![Person zuweisen](../bilder/assign-concept/z22-person-dialog-desktop.png) | ![Person zuweisen](../bilder/assign-concept/z22-person-dialog-phone.png) |
| ![Formular zuweisen](../bilder/assign-concept/z11-form-dialog-desktop.png) | ![Formular zuweisen](../bilder/assign-concept/z11-form-dialog-phone.png) |
| ![Newsletter, Adresse, Website-Anbindung](../bilder/assign-concept/z17-settings-desktop.png) | ![Newsletter, Adresse, Website-Anbindung](../bilder/assign-concept/z17-settings-phone.png) |

**Zustände:** Vorschau lädt (Platzhalter in Inhaltsform), Laden fehlgeschlagen („Erneut versuchen“), inzwischen
geändert, noch kein zweiter Kunde, ohne Recht (kein Knopf).

| Rechner | Handy |
|---|---|
| ![Vorschau lädt](../bilder/assign-concept/z06-loading-desktop.png) | ![Vorschau lädt](../bilder/assign-concept/z06-loading-phone.png) |
| ![Laden fehlgeschlagen](../bilder/assign-concept/z23-load-error-desktop.png) | ![Laden fehlgeschlagen](../bilder/assign-concept/z23-load-error-phone.png) |
| ![Inzwischen geändert](../bilder/assign-concept/z07-changed-desktop.png) | ![Inzwischen geändert](../bilder/assign-concept/z07-changed-phone.png) |
| ![Kein zweiter Kunde](../bilder/assign-concept/z24-no-target-desktop.png) | ![Kein zweiter Kunde](../bilder/assign-concept/z24-no-target-phone.png) |
| ![Ohne Recht](../bilder/assign-concept/z08-no-right-desktop.png) | ![Ohne Recht](../bilder/assign-concept/z08-no-right-phone.png) |

## Objekt-Inventar

Aus `migrations/0001–0035` (Stand `origin/main`). Recht und Protokoll sind für jede Zeile die oben genannten.

| Objekt, Knopf wo | Wandert mit (Tabellen) | Konflikt beim Zielkunden | Gesperrt, solange |
|---|---|---|---|
| **Person**, Seite der Person | `mandant_mitglieder`; Gruppen wählt man beim Ziel, alte in `user_group_members` entfallen. Konto, Passkeys, Geräte bleiben an der Person | schon Mitglied: nur die alte Zuordnung endet, gewählte Gruppen kommen dazu. War es der einzige Kunde: die Person wechselt, sie wird nicht gesperrt | Person verwaltet alle Kunden (braucht keine Zuordnung) |
| **Gruppe**, Personen & Rechte | `user_groups`, `user_group_rights`, auf Wunsch Mitglieder samt Zugang beim Ziel; `gruppe_newsletter` wird entfernt | gleicher Name: „Name (2)“ | – |
| **Empfänger**, Liste | `contacts`, `abos` (in den gewählten Newsletter), `contact_tags`, `tag_anmeldungen`, `email_changes`, `notify_log`; Haken „Einwilligung gilt dort“ ist Pflicht | gleiche Adresse: zusammenführen, strengster Status gewinnt (abgemeldet bleibt abgemeldet), beide Nachweise bleiben | ein Versand an sie ist freigegeben, läuft oder ist angehalten |
| **Newsletter (Liste)**, Einstellungen | `abos`, deren `contacts` samt allem oben, `tags`, `optin_ways`, `campaigns` samt `fotos`; Name des alten Kunden eintippen | in den Newsletter des Ziels zusammenführen, dessen Texte und Einstellungen gelten; der alte Kunde behält einen leeren | wie bei Empfänger, für alle seine Versände |
| **Tag**, Tags | `tags`, `contact_tags`, `tag_anmeldungen`, Formulare dieses Tags; Adressen nur mit diesem Tag ziehen um, andere werden beim Ziel angelegt (Haken Einwilligung) | gleicher Name: Einträge kommen beim vorhandenen Tag dazu | ein Versand mit diesem Tag (`campaign_tags`) ist freigegeben, läuft oder ist angehalten |
| **Formular**, Formulare | `optin_ways` mit Bestätigungs-Mail; sein Tag samt Einträgen, wenn nur dieses Formular ihn nutzt, sonst gleichnamiger Tag beim Ziel; eigene Adresse in Mails fällt auf den Standard des Ziels | gleicher Name: „Name (2)“ | Bot-Schutz an und Ziel ohne Schlüssel; Tag wie oben in einem Versand |
| **Entwurf / Versand**, Entwürfe, Versände | `campaigns`, referenzierte `fotos`, Zahlen aus `deliveries`; Adressen im Bericht bleiben beim alten Kunden; Entwurf nimmt Mailserver-Standard und keine Tag-Auswahl | keiner | freigegeben, läuft oder angehalten |
| **Mailserver**, Mailserver | `mailserver` (Zugangsdaten, Absender, Grenzen); Entwürfe/Newsletter, die ihn nutzen, fallen auf den Standard zurück | Ziel hat einen Standard: kommt als weiterer dazu | ein freigegebener Versand nutzt ihn, oder er ist der Standard des ersten Kunden (Anmelde-Mails) |
| **Adresse (Domain)**, Einstellungen | `customer_hosts`, `mandanten.link_mode/link_url`; alte Links beider bleiben gültig | Ziel hat eine: wird ersetzt, deren Links funktionieren weiter | – |
| **Website-Anbindung**, Einstellungen | `website_schluessel`, `turnstile_secret` | Ziel hat eine: wird ersetzt, dessen Website muss neu eingerichtet werden (steht in der Vorschau) | – |

**Ohne eigenen Knopf:** Einwilligungs-Nachweise, Tags an Personen und Fotos wandern mit ihrem Objekt (ein noch
anderswo genutztes Foto wird kopiert). Vorlagen gibt es nicht. Farbe, Texte, Datenschutz, Impressum, Prüfadressen
sind Eigenschaften des Kunden. Protokoll bleibt. Importe werden nicht gespeichert. Sitzungen, Anmelde-Codes,
Vorschauen sind kurzlebig. Server-Einstellungen (`einstellungen`) gelten für alle. Kunden sind das Ziel selbst.

## Dasselbe per MCP

Ein Werkzeug `customer_assign`: `object_type` (`person`, `group`, `recipient`, `newsletter`, `tag`, `form`,
`campaign`, `mail_server`, `domain`, `website_connection`), `ids`, `target_customer`, bei Personen `group_ids`,
bei Empfängern `target_newsletter`, bei Empfängern und Tags `consent_confirmed`. Aufruf ohne Code liefert die
Vorschau und `confirmation_code`, Aufruf mit Code weist zu; Code verfällt, wenn sich die Vorschau ändert. Gleiche
Funktion im Kern, also gleiches Recht, gleiche Sperren, gleiches Protokoll. Endpunkte der Oberfläche:
`POST /verwaltung/api/assign/preview` und `POST /verwaltung/api/assign`.

## Bauschnitt

Ein Modul `src/assign.rs` (Vorschau + Ausführen je Objektart), ein Dialog `AssignDialog.svelte`. Jeder Schritt:
Test erst rot, E2E mit MariaDB und Mailpit, Browser-Test hell und dunkel, 390 px und Rechner.

1. **Gerüst + Person:** Modul, Endpunkte, Dialog, `customer_assign`, Protokoll, 403-Test. Vorhandenen Stand in
   `k-8466046a-kunden` (Seite je Person) übernehmen, nicht neu bauen.
2. **Empfänger:** Zusammenführen, Sperren, Vorschau-Code; Migration: `deliveries.contact_id` darf leer sein, Abmelde-Links auch auf der alten Adresse annehmen.
3. **Formulare, Tags:** Nachweise, gleichnamige Tags; Migration: alter Website-Schlüssel noch 30 Tage.
4. **Entwürfe, Versände:** Fotos, Berichtszahlen; Migration: Tag-Namen am Versand festhalten.
5. **Mailserver, Domain, Website-Anbindung, Gruppen:** alte Links bleiben gültig.
6. **Newsletter (Liste):** setzt 2–5 zusammen.

Nicht in diesem Bau: Kunden löschen (2599BBF6), Personen anlegen und Zugang (A47DE3A2); Kunde hinzufügen,
entfernen und sperren auf der Seite je Person bleiben Teil von 8466046A wie im Kartentext.
