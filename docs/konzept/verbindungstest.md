# Verbindung testen: Mailserver und Absender-Domain (Karte 535C313E)

Internes Kurzkonzept, Stand 20.12.2026.

**Wo:** ein Knopf „Verbindung testen“ je Mailserver auf der Seite „Mailserver“, kein zweiter Ort. Derselbe Bericht
über den Assistenten (`mail_server_check`).

**Verbindung:** Servername auflösen, Verbindung aufbauen, Verschlüsselung, Anmeldung, Absender prüfen. Beim Absender
wird nur `MAIL FROM` angemeldet und sofort zurückgenommen; kein Empfänger, kein Inhalt, keine Mail. Geprüft wird der
gespeicherte Stand, nie ungespeicherte Angaben aus dem Dialog: So kann niemand das gespeicherte Passwort an ein anderes
Ziel schicken. Ziele im eigenen oder privaten Netz bleiben gesperrt wie beim Versand.

**Animation** nach Timetrack (`CheckStepper.svelte`): Solange die eine Anfrage läuft, warten alle Schritte; danach
erscheinen sie nacheinander mit gemessener Dauer. Wer reduzierte Bewegung eingestellt hat, sieht sie sofort.

**DNS der Absender-Domain** (Domain der Absenderadresse, die der gewählte Kunde nutzt):

| Eintrag | In Ordnung | Sonst |
|---|---|---|
| SPF | genau ein `v=spf1`, der die Adresse des Postausgangs erlaubt | fehlt / prüfen; Wert nennt der Mail-Anbieter |
| DKIM | Schlüssel unter dem Selector (ohne Angabe: übliche Namen) | ohne Selector „offen“, mit Selector „fehlt“ |
| DMARC | `v=DMARC1` an der Domain oder darüber | fehlt: `_dmarc` TXT `v=DMARC1; p=none` |
| MX | Domain nimmt Mails an | fehlt: Antworten kämen nicht an |

„Offen“ heißt: nicht abfragbar oder nicht bestimmbar, nie „fehlt“. Werte, die nur der Mail-Anbieter kennt, werden
nicht erfunden.

**Rechte:** `mailserver.verwalten`, wie die Test-Mail. Kunden sehen bei gemeinsamen Servern keine Adresse, keinen Port
und keinen Benutzer.

**Nicht dabei:** PTR und Sperrlisten (Karte B4361309), eigene DKIM-Schlüssel je fremder Domain (Karte D0973A91).
