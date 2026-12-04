# Verwalter-Oberfläche

Stand 4.12.2026. Auftrag: eine Oberfläche für die Person, die den Newsletter betreut, angelehnt an die
Weboberfläche von [thermoctl](https://github.com/MagicalWig34653/thermoctl). Sie ergänzt die Bedienung durch den
Assistenten (MCP), ersetzt sie aber nicht. Beide nutzen **dieselben Benutzer, Gruppen und Rechte**
(`src/benutzer.rs`, Migration `0010_benutzer.sql`); der Remote-MCP meldet sich über OAuth mit demselben
Benutzer an. Es gibt also nur einen Zugang je Person.

## 1. Bezug auf thermoctl

| Vorbild (thermoctl) | Übernommen | Abweichung |
|---|---|---|
| ![](../bilder/verwaltung/thermoctl/vorbild-uebersicht.png) | Seitenleiste links (256 px) mit Logo-Zeile, Gruppenüberschriften, Symbol je Eintrag, unten „Konto“, „Abmelden“; Kopfleiste mit Pfad („Newsletter › Empfänger“) und Knopf „Darstellung“ (Palette); große Überschrift mit einem Satz darunter; Kennzahl-Kacheln „Auf einen Blick“; Warnungen als gelbe Leiste | Keine Einstellungssuche und kein anpassbares Dashboard (zu wenig Seiten, um das zu brauchen) |
| ![](../bilder/verwaltung/thermoctl/vorbild-benutzer.png) | „Personen & Rechte“ mit Reitern „Benutzer“ / „Gruppen und Rechte“, Karten je Benutzer mit „Angelegt … · Letzte Anmeldung …“, Gruppe wählen, „Sperren“ als zurückhaltender roter Knopf, Hinweis „Du“ am eigenen Eintrag | Kein Zugang durch andere einrichten: Neue Benutzer und neuer Passkey nur über den einmaligen Link per Mail (Konzept 2.3) |
| ![](../bilder/verwaltung/thermoctl/vorbild-dunkel-handy.png) | Dunkelmodus mit Zinc-Tönen (`oklch`, shadcn-svelte), Handy-Ansicht mit Schublade statt Leiste, Kacheln zweispaltig, Listen als Karten | – |
| ![](../bilder/verwaltung/thermoctl/vorbild-anmeldung.png) | Schlichte Anmeldekarte mittig, Fehlermeldung unter dem Feld | Nur „Mit Passkey anmelden“, kein Adress- oder Passwortfeld; zusätzlich „Kein Passkey zur Hand?“ |

Technisch dieselbe Grundlage wie thermoctl: Svelte 5, Tailwind 4, shadcn-svelte (bits-ui), Lucide-Symbole,
Design-Tokens in `oklch`, Dunkelmodus über die Klasse `dark` am `<html>` (Wahl „System / Hell / Dunkel“ im
Browser gespeichert), Fokusrahmen 2 px, Sprunglink „Zum Inhalt“, Schublade mit Fokusführung und `inert`.

**Kein Fremd-Branding:** Name in der Leiste ist der konfigurierte Absender (`NEWSLETTER_SENDER_NAME`, im
Beispiel „Beispielpraxis“) mit dem Zusatz „Newsletter“; Akzentfarbe ist die konfigurierte
(`NEWSLETTER_ACCENT_COLOR`, Beispiel `#0054a3`), nicht das Türkis von thermoctl. Keine Logos, kein Fußzeilen-
Hinweis von thermoctl.

## 2. Aufbau und Navigation

Adresse: `/verwaltung/…` (eigene Einstiegsseite `verwaltung.html`, die Leser-Seiten bleiben unverändert).

```
┌──────────────┬──────────────────────────────────────────────┐
│ Beispielpraxis│ Newsletter › Empfänger                  [🎨] │
│ Newsletter    ├──────────────────────────────────────────────┤
│               │ Empfänger                                    │
│ ARBEIT        │ Wer den Newsletter bekommt und wer nicht.    │
│ ▣ Übersicht   │                                              │
│ ☺ Empfänger   │ [Suche…] [Status ▾]            [Export CSV]  │
│ ✉ Versände    │ ┌────────────────────────────────────────┐   │
│ ⇪ Import      │ │ anna@example.test  angemeldet  3.12.   │   │
│               │ └────────────────────────────────────────┘   │
│ VERWALTUNG    │                                              │
│ ⚇ Personen    │                                              │
│ ⚙ Einstellungen│                                             │
│───────────────│                                              │
│ ☺ Konto       │                                              │
│ ⇥ Abmelden    │                                              │
└──────────────┴──────────────────────────────────────────────┘
```

Einträge erscheinen nur, wenn der Benutzer das Recht dafür hat. Ein Direktaufruf ohne Recht zeigt
„Nicht freigegeben“ mit dem Hinweis, wen man fragen kann (wie thermoctl).

## 3. Seiten

| Seite | Inhalt | Recht |
|---|---|---|
| **Anmelden** | „Mit Passkey anmelden“; „Kein Passkey zur Hand?“ fordert per Adresse einen Link an (immer gleiche Antwort) | – |
| **Passkey einrichten** (`/verwaltung/einrichten?token=…`) | Begrüßung, Gerätename, „Passkey einrichten“; Einladung 48 h, Link vom Server oder für neuen Passkey 60 min, einmal; danach angemeldet | – |
| **Übersicht** | Kacheln: Angemeldete, Unbestätigte, letzter Versand (Betreff, Datum), Zustellquote und Abmeldequote des letzten Versands; Warnungen (Versand angehalten, Fehlschläge, Grenze des Mail-Anbieters erreicht, kein Verwalter mit Passkey) | `kontakte.lesen` |
| **Empfänger** | Suche (Teil der Adresse), Filter: angemeldet, unbestätigt, abgemeldet, bereinigt, unzustellbar; Liste seitenweise; „Empfänger hinzufügen“ (Bestätigungs-Mail, nie direkt aktiv) | `kontakte.lesen`, Anlegen `kontakte.anlegen` |
| **Empfänger – Einzelansicht** | Status, Herkunft, Einwilligungsnachweis (Zeit, IP, Textfassung), Verlauf (Anmeldung, Bestätigung, Sendungen, Abmeldung, Änderungen durch Mitarbeiter); „Abmelden“ mit Rückfrage | `kontakte.lesen`, Abmelden `kontakte.abmelden` |
| **Export** | CSV aller Empfänger im aktuellen Filter (Adresse, Status, Herkunft, Daten) | `kontakte.export` |
| **Versände** | Liste: Entwürfe, freigegeben, läuft, angehalten, fertig; „Neuer Entwurf“ | `versand.lesen` |
| **Versand – Einzelansicht** | Entwurf bearbeiten (Betreff, Text, optional HTML); „Test-Mail an mich“ (nur an die eigene Adresse); Freigabe nur mit dem Code aus der letzten Test-Mail (wie beim Assistenten); laufender Versand mit Fortschritt und „Anhalten“/„Fortsetzen“; Bericht mit Fehlschlägen und Hinweisen | Ansehen `versand.lesen`, Bearbeiten/Test `versand.bearbeiten`, Freigeben/Anhalten `versand.freigeben` |
| **Import** | Mailchimp-Export (angemeldet, abgemeldet, bereinigt) hochladen, Zeitzone wählen; immer zuerst **Probelauf** mit Bericht (maskierte Adressen), danach „Import ausführen“ mit denselben Dateien | `import.ausfuehren` |
| **Personen & Rechte** | Reiter „Benutzer“ (anlegen per Einladungslink, Gruppen zuweisen, sperren/entsperren; der letzte Verwalter ist nicht sperrbar), „Gruppen und Rechte“ (Rechte als Liste mit Beschreibung), „Protokoll“ (wer hat wann was geändert) | Benutzer/Protokoll `benutzer.verwalten`, Gruppen `gruppen.verwalten` |
| **Einstellungen** | Nur anzeigen: Texte der Anmeldeseite, Absender, öffentliche Adresse, Akzentfarbe, Fassung des Einwilligungstextes, Mengengrenzen (pro Minute/Stunde/Tag). Keine Secrets (kein SMTP-Passwort, keine Datenbank-Adresse). Änderungen weiter über die Konfiguration | `einstellungen.lesen` |
| **Konto** | Eigener Name, Adresse, Gruppen, Rechte; Passkeys anlegen, umbenennen, entfernen (der letzte bleibt) | – (angemeldet) |

„Unzustellbar“ heißt: Die letzte Sendung an den Empfänger ist endgültig fehlgeschlagen (Status bleibt
angemeldet, bis der Empfänger bereinigt wird). „Bereinigt“ ist der Status `cleaned` aus dem Import.

## 4. Rechte und Sicherheit

- **Jede Route prüft genau ein Recht** (Tabelle oben). Ohne Gruppe darf ein Benutzer nichts; ein gesperrter
  Benutzer verliert sofort Sitzungen und Rechte. Rechte sind eine feste Liste im Programm
  (`benutzer::RECHTE`), die Zuordnung zu Gruppen steht in der Datenbank.
- **Gruppen zum Start** (Entscheidung 9, Vorschlag als Standard, Frage an Lino auf Karte 54BF755E):
  „Verwaltung“ (alle Rechte) und „Adresspflege“ (`kontakte.lesen`, `.anlegen`, `.aendern`, `.abmelden`).
- **Sitzung:** Cookie `nl_verwaltung` (`HttpOnly`, `SameSite=Strict`, `Secure` bei https, Pfad
  `/verwaltung`), nur der Hash liegt in der Datenbank; Ende nach 30 min ohne Nutzung, spätestens nach 12 h.
- **CSRF:** Jede ändernde Anfrage ist JSON, kommt vom eigenen Ursprung und trägt das Sitzungs-Token
  `X-CSRF-Token`; sonst `403` ohne Änderung.
- **Anmeldung:** nur Passkey (WebAuthn, auffindbare Schlüssel, Benutzerprüfung Pflicht), gleiche Antwort für
  jeden Fehler, Drosselung je IP. Der erste Verwalter entsteht auf dem Server: `newsletter benutzer anlegen
  --email … --name …` gibt einen einmaligen Einrichtungslink aus; es gibt keinen Standardzugang.
- **Letzter Verwalter:** Der letzte aktive Benutzer mit `benutzer.verwalten` lässt sich weder sperren noch
  aus seiner Gruppe nehmen, noch kann seiner Gruppe das Recht entzogen werden.
- **Mitarbeiter setzen Adressen nie ohne Bestätigungs-Mail aktiv** (Entscheidung 9). Abgemeldete oder
  bereinigte Kontakte werden nicht wieder aktiv gesetzt; das geht nur durch eine neue Anmeldung des Lesers.
- **Protokoll:** Anlegen, Sperren, Gruppen, Rechte, Abmelden durch Mitarbeiter, Freigabe, Anhalten und Import
  schreiben eine Zeile in `audit_log` (ohne Adressen).
- **Test-Mails** gehen nur an die eigene Adresse des angemeldeten Benutzers.

## 5. Barrierefreiheit und Darstellung

Hell und dunkel (System, Hell, Dunkel wählbar), Desktop und Handy (unter 1024 px Schublade), Kontrast
mindestens 4,5:1 für Text, sichtbarer Fokus, jedes Feld mit Beschriftung, Fehlermeldungen mit `role="alert"`
und am Feld verknüpft, Überschriften-Reihenfolge, nach Seitenwechsel Fokus auf den Inhalt. Wording auf
Deutsch, knapp wie bei thermoctl und möglichst ohne Anrede („Empfänger hinzufügen“, „Kein Passkey zur Hand?“);
wo eine Anrede nötig ist, „Sie“ wie auf den Leser-Seiten.

## 6. Tests

- Rust (`tests/verwaltung.rs`): fehlendes Recht je Route (`403`), ohne Sitzung `401`, CSRF (ohne Token,
  falscher Ursprung, kein JSON), Sitzungsablauf, letzter Verwalter, Empfänger anlegen schickt
  Bestätigungs-Mail und bleibt unbestätigt.
- Browser (`e2e/verwaltung.mjs`, Playwright) gegen MariaDB und Mailpit: Anmeldung, Einladung über den Link aus
  Mailpit, Empfänger suchen/filtern/abmelden, Entwurf → Test-Mail → Freigabe mit Code → Bericht, Import mit
  Probelauf, Benutzer anlegen und sperren. Nur Adressen unter `example.test`; kein Test klickt `mailto:`,
  `tel:` oder `sms:` (die Seiten enthalten solche Links nicht, ein Test prüft das).
- Bilder aller Seiten hell/dunkel, Desktop/Handy: `make bilder-verwaltung` nach `docs/bilder/verwaltung/`.

## 7. Nicht in diesem Schritt

Adresse eines Empfängers ändern (Recht `kontakte.aendern` ist vorhanden, die Seite folgt), Einstellungen
ändern, Zielgruppen/Verteiler, Passkeys, Löschung auf Wunsch (Konzept 4.3).
