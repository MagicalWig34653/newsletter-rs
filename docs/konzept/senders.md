# Absender und Domains neben den Mailservern

Stand 21.12.2026, Karte CE415332 (Auftrag Lino, HITL 12:47 und 14:25). Beispielwerte unter `example.test`.

## 1. Worum es geht

Lino: „Ich stelle mir vor, dass ich neben Mailserver auch eine Domain hinzufügen kann. Ich wähle dann aus, über welchen
Mailserver das läuft und wie die Domain heißt und wie der Absender heißen soll (Domain kann sich aus dem Absender
auslesen). Und dann bekomme ich die Einträge, die ich setzen soll.“

Heute stecken Absendername und Absenderadresse im Mailserver. Für jede weitere Absenderadresse braucht es einen
zweiten Mailserver mit denselben Zugangsdaten. Die DNS-Einträge zeigt nur „Verbindung testen“, und zwar ohne fertigen
Wert für DKIM.

## 2. Vorschlag

1. **Neue Seite „Absender“** unter Verwaltung, direkt unter „Mailserver“. Ein Absender hat Name, Adresse, optional
   „Antworten an“, den Mailserver und den DKIM-Weg. Die Domain liest das Programm aus der Adresse, sie ist kein
   eigenes Feld.
2. **Ein Mailserver ist nur noch der Zugang:** Server, Port, Verschlüsselung, Anmeldung, Grenzen. Die Felder für den
   Absender entfallen dort (nichts doppelt). „Verbindung testen“ prüft weiter die Verbindung; die DNS-Prüfung zieht
   auf die Seite des Absenders um (eine Stelle).
3. **Newsletter wählen einen Absender** statt eines Mailservers: ein Standard für alle, je Newsletter lässt sich ein
   anderer wählen. Das ist dieselbe Regel wie heute bei den Mailservern (Entscheidung 9BF35111). Der Mailserver ergibt
   sich aus dem Absender. Offene Entwürfe folgen und brauchen danach eine neue Test-Mail; freigegebene Versände
   behalten den geprüften Absender.
4. **DNS-Einträge zum Kopieren mit Live-Prüfung je Eintrag** (Seite des Absenders, „Erneut prüfen“). Die Prüfung ist
   die vorhandene aus `mail_check.rs`, um fertige Werte ergänzt:

   | Eintrag | Name | Wert zum Kopieren | Prüfung |
   |---|---|---|---|
   | SPF (TXT) | `verein.example.test` | bekannter Anbieter: dessen `include:` (z. B. Microsoft 365, Google, IONOS, Strato, All-Inkl, Hetzner), sonst `a:<Postausgang>`; ein vorhandener Eintrag wird ergänzt, nicht verdoppelt | erlaubt der Eintrag den Mailserver? |
   | DKIM (TXT) | `nl<Nr>._domainkey.verein.example.test` | selbst signieren: `v=DKIM1; k=rsa; p=…` fertig; Anbieter-Schlüssel: kein Wert (nennt der Anbieter) | selbst: steht genau unser Schlüssel dort? Anbieter: gibt es unter dem Selector einen? |
   | DMARC (TXT) | `_dmarc.verein.example.test` | `v=DMARC1; p=none; rua=mailto:<Antworten-an, sonst Absenderadresse>` | vorhanden (auch von der Hauptdomain geerbt)? |
   | MX (freiwillig) | `verein.example.test` | nennt der Postfach-Anbieter | kommen Antworten an? |

   **SPF, wenn schon ein Eintrag da ist:** Die Zeile zeigt „Jetzt bei der Domain: v=spf1 include:a.example.test ~all“
   und als Wert zum Kopieren den ganzen ergänzten Eintrag „v=spf1 include:a.example.test include:<Anbieter> ~all“,
   nie einen zweiten.

   **DMARC-Berichte** sind technische Sammel-Mails. Sie gehen an „Antworten an“, wenn eingetragen, sonst an die
   Absenderadresse; der Hinweis daneben sagt das, die Adresse lässt sich im kopierten Wert ändern.

   **Return-Path:** keine eigene Zeile. Das Programm schickt mit der Absenderadresse als Umschlag-Absender; ihr
   SPF-Eintrag deckt ihn ab. Ausnahme (Karte A4F0A6C5): Bei fremder Domain mit passender eigener Unterschrift ist
   der Umschlag-Absender das Postfach des Mailservers, und SPF ist dann nicht nötig (`send-as-domain.md`, Punkt 3). Manche Anbieter (z. B. Microsoft 365, Google) setzen den Umschlag-Absender auf ihre
   eigene Domain; dann zählt für DMARC allein DKIM, und genau das prüft die DKIM-Zeile. Eigene
   Rückläufer-Unteradressen wären ein späterer Ausbau (Konzept D0973A91, Frage 1).
5. **Status je Absender:** „verein.example.test ist eingerichtet“ (SPF, DKIM und DMARC in Ordnung), „Bei … fehlt noch:
   DKIM, DMARC“ oder „noch nicht geprüft“. Das Ergebnis der letzten Prüfung wird gespeichert; die Liste fragt das DNS
   nicht bei jedem Aufruf ab.
6. **Warnung beim Versand:** Test-Mail und Freigabe nennen fehlende Einträge („Bei verein.example.test fehlt noch:
   DKIM“), sperren aber nichts. So steht es auch im Konzept D0973A91.
7. **DKIM (entschieden, Lino 21.12. 14:25):** Beim Anlegen wählbar:
   - **„Das Newslettersystem unterschreibt selbst“** (Vorschlag): RSA 2048 je Absender, der private Schlüssel liegt
     verschlüsselt wie die Mailserver-Passwörter und wird nie angezeigt. Jede Mail mit diesem Absender wird
     unterschrieben. Selector `nl<Nummer des Absenders>`. *Abweichung beim Bau:* nicht mit der DKIM-Funktion von
     `lettre`, sondern mit einem eigenen kleinen Signierer (RFC 6376, `ring`): `lettre`s DKIM zog `rsa` 0.9 und
     `curve25519-dalek` 4 mit offenen Sicherheitsmeldungen (RUSTSEC-2023-0071, RUSTSEC-2026-0620) herein, und
     `cargo audit` in der CI schlug an. Für Lino ändert sich nichts: gleiche Unterschrift, gleicher DNS-Eintrag.
   - **„Schlüssel vom Mail-Anbieter“:** Selector eintragen (freiwillig, sonst die üblichen Namen), nur prüfen, nicht
     unterschreiben.
8. **„Verbindung testen“ und Prüf-Mail:** „Verbindung testen“ auf „Mailserver“ prüft danach nur die Verbindung
   (Server, Verschlüsselung, Anmeldung) und dazu den Absender des Standards. Die DNS-Prüfung gibt es nur noch beim
   Absender. Die Prüf-Mail zur DKIM-Unterschrift (Konzept Zustellbarkeit, Paket C) ist nicht gebaut und bleibt dort
   eingeplant: Sie zeigt, ob die Unterschrift beim Empfänger besteht, das DNS nur, ob der Schlüssel steht.
9. **Löschen und Schlüsselwechsel:** Löschen geht nicht beim Standard, bei einem Absender, den ein Newsletter gewählt
   hat, und solange ein Versand mit ihm offen ist; fertige Versände behalten ihren Bericht. Wechselt man von „selbst
   unterschreiben“ zu „Anbieter“, wird der Schlüssel gelöscht (Hinweis im Dialog).
   Zurück zu „selbst unterschreiben“ erzeugt einen neuen Schlüssel; den Eintrag zeigt die Seite dann neu an.
10. **Assistent (MCP):** `senders` (Liste mit Status), `sender_save` (anlegen/ändern), `sender_dns` (Einträge und
   Live-Prüfung), `sender_default`, `sender_assign`, `sender_delete`. `mail_server_assign` entfällt, denn gewählt wird
   jetzt der Absender; `mail_server_check` prüft wie die Oberfläche nur noch die Verbindung. Wer was darf, bleibt wie bei den Mailservern: Anlegen, Ändern, Löschen und Standard nur, wer
   alle Newsletter verwaltet; die Auswahl je Newsletter, wer dort `mailserver.verwalten` hat.

## 3. Umstellung ohne Änderung beim Versand

Migration: Aus jedem Mailserver wird ein Absender mit dessen Name, Adresse und „Antworten an“. Der Absender des
Standard-Mailservers wird der Standard, die Zuweisung eines Newsletters zeigt auf den Absender seines Mailservers.
Danach verschickt jeder Newsletter mit genau demselben Absender über denselben Server wie vorher. Bestehende
Absender bekommen „Schlüssel vom Mail-Anbieter“ (heute unterschreibt der Anbieter oder niemand). „Selbst
unterschreiben“ schaltet Lino je Absender ein, sobald er den Eintrag setzen will. Die alten Spalten bleiben bis zum
Aufräumen (Rückweg auf das vorige Abbild).

Mailserver, die die Migration 0057 nur wegen eines eigenen Absenders je Kunde kopiert hat (gleiche Zugangsdaten,
Name „Bezeichnung – Kunde“), bleiben zunächst stehen; die Migration löscht keine Zugangsdaten. Mit Absendern sind
sie überflüssig: Lino stellt deren Absender auf den ursprünglichen Server um und löscht die Kopie. Das Löschen geht
nur, wenn kein Absender mehr darauf zeigt.

## 4. Bilder (echte Oberfläche, nachgestellte Daten)

*Hier prüfen:* Liste der Absender mit Status je Domain; die Auswahl „Dieser Newsletter versendet als“ ersetzt die auf
„Mailserver“.

![Absender, Rechner hell](../bilder/sender-concept/liste-desktop-hell.webp)

![Absender, Handy dunkel](../bilder/sender-concept/liste-phone-dunkel.webp)

*Hier prüfen:* Anlegen mit Name, Adresse (die Domain steht darunter), Mailserver und DKIM-Weg; darunter der Weg
„Schlüssel vom Mail-Anbieter“ mit Selector und der Zustand ohne Mailserver.

![Absender anlegen, Rechner dunkel](../bilder/sender-concept/anlegen-desktop-dunkel.webp)

![Absender anlegen, Handy hell](../bilder/sender-concept/anlegen-phone-hell.webp)

![Schlüssel vom Mail-Anbieter, Rechner hell](../bilder/sender-concept/anbieter-desktop-hell.webp)

![Noch kein Mailserver, Handy dunkel](../bilder/sender-concept/leer-phone-dunkel.webp)

*Hier prüfen:* DNS-Einträge mit „Kopieren“ und Prüfergebnis je Eintrag.

![DNS-Einträge, Rechner hell](../bilder/sender-concept/dns-desktop-hell.webp)

![DNS-Einträge, Handy dunkel](../bilder/sender-concept/dns-phone-dunkel.webp)

## 5. Offen für Lino

Keine Frage zu DKIM (entschieden). Zum Konzept selbst genügt ein Ja; das Zusammenführen wartet darauf. DNS-Einträge
setzt Lino selbst, es gibt keinen Deploy.
