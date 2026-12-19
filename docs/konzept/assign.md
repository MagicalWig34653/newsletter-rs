# Anderem Kunden zuweisen (internes Bau-Konzept)

Karte 8466046A, Stand 19.12.2026. Intern: keine Freigabe durch Lino, gebaut wird direkt nach der Abnahme
(Lino 19.12.). Alle Entscheidungen sind getroffen. Bilder: Entwürfe mit erfundenen Beispieldaten.

## Ein Weg in der Oberfläche

1. Am Objekt **„Anderem Kunden zuweisen“** (Empfänger: ankreuzen, auch mehrere).
2. Zielkunde wählen (stillgelegte Kunden stehen nicht zur Wahl; aus ihnen heraus darf zugewiesen werden).
3. Vorschau: **Das geht mit**, **Das ändert sich**, **Schon vorhanden**, oder **Geht gerade nicht** mit Grund und
   nächstem Schritt.
4. **Zuweisen.** Hat sich seit der Vorschau etwas geändert, passiert nichts und die neue Vorschau erscheint.

Ein Dialog für alle Objektarten, keine eigene Seite „Zuweisen“, kein zweiter Knopf „verschieben“ (der heutige
Entwurf in `k-8466046a-kunden` heißt „Verschieben“ und „Zugang geben“; beides wird ersetzt).

**Wörter in der Oberfläche:** **Person** (Linos „Benutzer“, Menü „Personen & Rechte“); eine Person **gehört zu**
einem Kunden; **Anmeldung** sind Passwort und Passkeys; **Vorschau** ist die Liste vor dem Zuweisen („Übersicht“
ist nur der Menüpunkt).

**Wer darf es:** nur wer alle Kunden verwaltet (`superadmin`); sonst fehlt der Knopf, Server und MCP antworten 403.
**Wie:** eine Transaktion, ganz oder gar nicht. **Protokoll:** je ein `audit_log`-Eintrag beim alten
(`assigned_out`) und beim neuen Kunden (`assigned_in`): wer, wann, Oberfläche oder
Assistent und in `details`: Objektart, IDs und Namen der betroffenen Objekte (bei Empfängern nur IDs), der andere
Kunde, zusammengeführte IDs, entfallene Gruppen und Einstellungen.

**Zurück** gibt es als Knopf „Rückgängig“ nicht; man weist beim neuen Kunden wieder zurück. Das stellt nicht
alles her. Trifft ein Fall zu, steht er fett im Dialog:

| Fall | Nach dem Zurückweisen fehlt |
|---|---|
| Zusammenführen (Empfänger, Tag, Newsletter) | die Einträge lassen sich nicht wieder trennen |
| Person, Gruppe | frühere Gruppen der Person, Newsletter-Auswahl der Gruppe |
| Website-Anbindung, Ziel hatte eine | die ersetzte Anbindung des Ziels ist gelöscht |
| Formular, Mailserver | Bezeichnung „(2)“, eigene Adresse in Mails, Mailserver-Wahl der Entwürfe |

Eine ersetzte Adresse (Domain) des Ziels geht nicht verloren: sie bleibt beim Ziel eingetragen und lässt sich in
den Einstellungen wieder wählen.

| Rechner | Handy |
|---|---|
| ![Empfänger auswählen](../bilder/assign-concept/z01-recipients-desktop.png) | ![Empfänger auswählen](../bilder/assign-concept/z01-recipients-phone.png) |
| ![Vorschau vor dem Zuweisen](../bilder/assign-concept/z03-preview-desktop.png) | ![Vorschau vor dem Zuweisen](../bilder/assign-concept/z03-preview-phone.png) |
| ![Fertig](../bilder/assign-concept/z04-done-desktop.png) | ![Fertig](../bilder/assign-concept/z04-done-phone.png) |
| ![Geht gerade nicht](../bilder/assign-concept/z05-blocked-desktop.png) | ![Geht gerade nicht](../bilder/assign-concept/z05-blocked-phone.png) |
| ![Formular zuweisen](../bilder/assign-concept/z11-form-dialog-desktop.png) | ![Formular zuweisen](../bilder/assign-concept/z11-form-dialog-phone.png) |
| ![Newsletter, Adresse, Website-Anbindung](../bilder/assign-concept/z17-settings-desktop.png) | ![Newsletter, Adresse, Website-Anbindung](../bilder/assign-concept/z17-settings-phone.png) |
| ![Adresse zuweisen](../bilder/assign-concept/z19-domain-dialog-desktop.png) | ![Adresse zuweisen](../bilder/assign-concept/z19-domain-dialog-phone.png) |
| ![Website-Anbindung zuweisen](../bilder/assign-concept/z20-website-dialog-desktop.png) | ![Website-Anbindung zuweisen](../bilder/assign-concept/z20-website-dialog-phone.png) |

**Zustände:** Vorschau lädt (Platzhalter in Inhaltsform), Laden fehlgeschlagen („Erneut versuchen“), inzwischen
geändert, noch kein zweiter Kunde, ohne Recht (kein Knopf).

| Rechner | Handy |
|---|---|
| ![Vorschau lädt](../bilder/assign-concept/z06-loading-desktop.png) | ![Vorschau lädt](../bilder/assign-concept/z06-loading-phone.png) |
| ![Laden fehlgeschlagen](../bilder/assign-concept/z23-load-error-desktop.png) | ![Laden fehlgeschlagen](../bilder/assign-concept/z23-load-error-phone.png) |
| ![Inzwischen geändert](../bilder/assign-concept/z07-changed-desktop.png) | ![Inzwischen geändert](../bilder/assign-concept/z07-changed-phone.png) |
| ![Kein zweiter Kunde](../bilder/assign-concept/z24-no-target-desktop.png) | ![Kein zweiter Kunde](../bilder/assign-concept/z24-no-target-phone.png) |
| ![Ohne Recht](../bilder/assign-concept/z08-no-right-desktop.png) | ![Ohne Recht](../bilder/assign-concept/z08-no-right-phone.png) |

## Seite der Person (Kartenkriterium 1)

Ziel der Zeile „Öffnen“ in „Personen & Rechte“, nur für die Verwaltung aller Kunden; nur dort steht der Knopf
für eine Person. Sie zeigt **jeden** Kunden der Person als Block mit seinen Gruppen (Änderungen gelten sofort),
je Block „Anderem Kunden zuweisen“ (der Block ist die Herkunft) und „Entfernen“, darunter „Kunde hinzufügen“
(Kunde und Gruppen wählen). Alles auch per MCP, mit gleichem Recht und Protokoll: `person_customers` (Aktionen `add`, `remove`, `unlock`,
Liste über `people`), Zuweisen über `customer_assign`. Die Werkzeuge `personen`/`person_kunde` des Zwischenstands
werden dabei englisch benannt, ihr `verschieben` entfällt.

**Letzten Kunden entfernen** sperrt nach Rückfrage (`disabled_at`, alle Sitzungen enden; Zuordnung und Gruppen
bleiben gespeichert). Die gesperrte Seite zeigt nur „gesperrt“, den Grund, „Entsperren“ und die gespeicherte
Zuordnung als Text: keine Marke „hat Zugang“, kein „Zuweisen“, „Entfernen“ oder „Hinzufügen“, bis entsperrt ist.
Zuweisen des einzigen Kunden sperrt nicht. Die eigene Person kann ihren letzten Kunden nicht entfernen. Wer alle Kunden
verwaltet, braucht keine Zuordnung und wird beim Entfernen des letzten Kunden nicht gesperrt.

| Rechner | Handy |
|---|---|
| ![Seite der Person](../bilder/assign-concept/z25-person-page-desktop.png) | ![Seite der Person](../bilder/assign-concept/z25-person-page-phone.png) |
| ![Kunde hinzufügen](../bilder/assign-concept/z28-person-add-desktop.png) | ![Kunde hinzufügen](../bilder/assign-concept/z28-person-add-phone.png) |
| ![Person zuweisen](../bilder/assign-concept/z22-person-dialog-desktop.png) | ![Person zuweisen](../bilder/assign-concept/z22-person-dialog-phone.png) |
| ![Letzten Kunden entfernen](../bilder/assign-concept/z26-person-last-desktop.png) | ![Letzten Kunden entfernen](../bilder/assign-concept/z26-person-last-phone.png) |
| ![Gesperrt](../bilder/assign-concept/z27-person-blocked-desktop.png) | ![Gesperrt](../bilder/assign-concept/z27-person-blocked-phone.png) |

## Objekt-Inventar

Aus `migrations/0001–0035` (Stand `origin/main`). Recht und Protokoll sind für jede Zeile die oben genannten.

| Objekt, Knopf wo | Wandert mit (Tabellen) | Konflikt beim Zielkunden | Gesperrt, solange |
|---|---|---|---|
| **Person**, Seite der Person, je Kunden-Block | `mandant_mitglieder`; Gruppen wählt man beim Ziel, alte in `user_group_members` entfallen. Konto, Passkeys, Geräte bleiben an der Person | schon Mitglied: nur die alte Zuordnung endet, gewählte Gruppen kommen dazu. War es der einzige Kunde: die Person wechselt, sie wird nicht gesperrt | Person verwaltet alle Kunden (braucht keine Zuordnung) oder ist gesperrt |
| **Gruppe**, Personen & Rechte | `user_groups`, `user_group_rights`, auf Wunsch gehören die Mitglieder dann auch zum Ziel; `gruppe_newsletter` wird entfernt | gleicher Name: „Name (2)“ | – |
| **Empfänger**, Liste | `contacts`, `abos` (in den gewählten Newsletter), `contact_tags`, `tag_anmeldungen`, `email_changes`, `notify_log`; Haken „Einwilligung gilt dort“ ist Pflicht | gleiche Adresse: zusammenführen, strengster Status gewinnt (abgemeldet bleibt abgemeldet), beide Nachweise bleiben | ein Versand an sie ist freigegeben, läuft oder ist angehalten |
| **Newsletter (Liste)**, Einstellungen | `abos`, deren `contacts` samt allem oben, `tags`, `optin_ways`, `campaigns` samt `fotos`; Name des alten Kunden eintippen | in den Newsletter des Ziels zusammenführen, dessen Texte und Einstellungen gelten; der alte Kunde behält einen leeren | wie bei Empfänger, für alle seine Versände |
| **Tag**, Tags | `tags`, `contact_tags`, `tag_anmeldungen`, Formulare dieses Tags; Adressen nur mit diesem Tag ziehen um, andere werden beim Ziel angelegt (Haken Einwilligung) | gleicher Name: Einträge kommen beim vorhandenen Tag dazu. Gleiche `kennung` bei anderem Namen: der Tag bekommt `kennung-2`; die Vorschau sagt, dass Einbindungen mit der alten Kennung anzupassen sind | ein Versand mit diesem Tag ist freigegeben, läuft oder ist angehalten, **oder ein Entwurf wählt ihn aus** (`campaigns.tag_id`, `campaign_tags`): die Vorschau nennt die Entwürfe, man nimmt den Tag dort heraus |
| **Formular**, Formulare | `optin_ways` mit Bestätigungs-Mail; sein Tag samt Einträgen, wenn nur dieses Formular ihn nutzt, sonst gleichnamiger Tag beim Ziel; eigene Adresse in Mails fällt auf den Standard des Ziels | gleicher Name: „Name (2)“ | Bot-Schutz an und Ziel ohne Schlüssel; sein Tag zieht mit und ist wie unter „Tag“ in einem Versand oder Entwurf gewählt |
| **Entwurf / Versand**, Entwürfe, Versände | `campaigns`, referenzierte `fotos`, Zahlen aus `deliveries`; Adressen im Bericht bleiben beim alten Kunden; Entwurf nimmt den Mailserver-Standard des Ziels, seine Tag-Auswahl wird auf gleichnamige Tags des Ziels übertragen | keiner | freigegeben, läuft oder angehalten; oder ein gewählter Tag fehlt beim Ziel (sonst ginge der Entwurf an alle) |
| **Mailserver**, Mailserver | `mailserver` (Zugangsdaten, Absender, Grenzen); Entwürfe/Newsletter, die ihn nutzen, fallen auf den Standard zurück | Ziel hat einen Standard: kommt als weiterer dazu | ein freigegebener Versand nutzt ihn, oder er ist der Standard des ersten Kunden (Anmelde-Mails) |
| **Adresse (Domain)**, Einstellungen | Zeile in `customer_hosts`, `mandanten.link_mode`, `link_url`; der alte Kunde nutzt wieder die System-Adresse; alte Links: siehe unten | Ziel hat eine: neue Mails nutzen die zugewiesene, die bisherige bleibt beim Ziel eingetragen | – |
| **Website-Anbindung**, Einstellungen | `website_schluessel`, `turnstile_secret` | Ziel hat eine: wird ersetzt, dessen Website muss neu eingerichtet werden (steht in der Vorschau) | – |

**Ohne eigenen Knopf:** Einwilligungs-Nachweise, Tags an Personen und Fotos wandern mit ihrem Objekt (ein noch
anderswo genutztes Foto wird kopiert). Vorlagen gibt es nicht. Farbe, Texte, Datenschutz, Impressum, Prüfadressen
sind Eigenschaften des Kunden. Protokoll bleibt. Importe werden nicht gespeichert. Sitzungen, Anmelde-Codes,
Vorschauen sind kurzlebig. Server-Einstellungen (`einstellungen`) gelten für alle. Kunden sind das Ziel selbst.

**Alte Links bleiben gültig**, auch nach mehrmaligem Weiterwandern und in jeder Reihenfolge. Heute gilt ein
Link-Token auf einer Kunden-Adresse (und unter `/k/<kennung>`) nur für diesen Kunden. Künftig haben Kunden, zwischen
denen etwas zugewiesen wurde, eine gemeinsame **Link-Gruppe** (neue Spalte `mandanten.link_group`, leer = nur man
selbst): jedes Zuweisen von Empfängern, Tags, Formularen, Newsletter oder Adresse legt die Gruppen von Herkunft und
Ziel zusammen. Ein Token gilt auf jeder Adresse seiner Gruppe. Gruppen werden nicht wieder getrennt, auch nicht beim
Zurückweisen.

| Beispiel | Gruppe danach | Abmelde-Link aus einer Mail von A |
|---|---|---|
| Empfänger A → B, später B → C | A, B, C | gilt |
| Empfänger A → B, später Adresse von A → C | A, B, C | gilt |

Maßgeblich für Daten und Gestaltung ist der Kunde, dem der Eintrag jetzt gehört. Die `customer_hosts`-Zeile wechselt
beim Zuweisen nur den Kunden und wird nicht gelöscht. Wird beim Zusammenführen ein Eintrag aufgelöst, bleiben seine
Abmelde- und Bestätigungs-Token in `former_link_tokens (token, kind, contact_id)` und wirken auf den verbleibenden
Eintrag. Tests im Bau: beide Zeilen der Tabelle und der Link eines aufgelösten Eintrags.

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
2. **Empfänger:** Zusammenführen, Sperren, Vorschau-Code; Migration: `deliveries.contact_id` darf leer sein, `mandanten.link_group`,
   `former_link_tokens`.
3. **Formulare, Tags:** Nachweise, gleichnamige Tags; Migration: alter Website-Schlüssel noch 30 Tage.
4. **Entwürfe, Versände:** Fotos, Berichtszahlen; Migration: Tag-Namen am Versand festhalten.
5. **Mailserver, Domain, Website-Anbindung, Gruppen:** Adresse nutzt `mandanten.link_group`.
6. **Newsletter (Liste):** setzt 2–5 zusammen.

Nicht in diesem Bau: Kunden löschen (2599BBF6), Personen anlegen und ihre Anmeldung (A47DE3A2). Die Seite der Person
samt Hinzufügen, Entfernen und Sperren gehört in Schritt 1.
