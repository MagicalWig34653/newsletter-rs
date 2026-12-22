# Newsletter zur Wunschzeit versenden

Karte 5DF8E4E1 · Konzept vom 22.12.2026 · noch nichts gebaut. Alle Bilder sind Entwürfe in der echten Oberfläche mit
erfundenen Daten. Der orange Rahmen zeigt, was neu ist.

**Kurz:** Beim Freigeben wählen Sie „Jetzt“ oder „Am … um … Uhr“. Bis dahin können Sie die Zeit ändern oder die
Planung abbrechen. Ein Assistent kann dasselbe.

**Ihre Entscheidung:** Soll es so gebaut werden? Dazu eine Einzelfrage auf der letzten Seite.

## 1. Beim Freigeben: „Jetzt“ oder später

Test-Mail und Code bleiben wie heute. Neu ist nur die Wahl darüber. „Jetzt“ ist vorausgewählt; wer nichts ändert,
arbeitet wie bisher. Der Knopf sagt, was passieren wird.

<div style="break-inside:avoid">

*Hier prüfen: Ist die Wahl an der richtigen Stelle und verständlich? (Rechner, Ansicht „Entwurf“, unten rechts; hell
und dunkel)*

<p><img src="../bilder/scheduled-send/release-desktop-light.webp" style="width:84%"></p>

</div>

<p><img src="../bilder/scheduled-send/release-desktop-dark.webp" style="width:84%"></p>

<div style="break-inside:avoid">

*Hier prüfen: dasselbe auf dem Handy, hell und dunkel.*

<p><img src="../bilder/scheduled-send/release-phone-light.webp" style="width:31%"> <img src="../bilder/scheduled-send/release-phone-dark.webp" style="width:31%"></p>

</div>

Liegt die Zeit in der Vergangenheit, sagt die Seite das sofort und der Knopf bleibt gesperrt.

<div style="break-inside:avoid">

*Hier prüfen: Reicht dieser Hinweis? (Handy, hell und dunkel)*

<p><img src="../bilder/scheduled-send/past-phone-light.webp" style="width:31%"> <img src="../bilder/scheduled-send/past-phone-dark.webp" style="width:31%"></p>

</div>

## 2. Bis dahin: ansehen, Zeit ändern, abbrechen

Der Newsletter steht unter „Versände“ als „geplant“. Seine Seite zeigt Tag, Uhrzeit und Empfängerzahl, daneben wie
heute die Vorschau.

<div style="break-inside:avoid">

*Hier prüfen: Sieht man auf einen Blick, wann er rausgeht? (Rechner, Seite eines Versands, hell und dunkel)*

<p><img src="../bilder/scheduled-send/planned-desktop-light.webp" style="width:84%"></p>

</div>

<p><img src="../bilder/scheduled-send/planned-desktop-dark.webp" style="width:84%"></p>

**Zeit ändern** braucht keinen neuen Code, weil sich weder Text noch Empfänger ändern. Auch „Jetzt versenden“ geht
von hier.

<div style="break-inside:avoid">

*Hier prüfen: Zeit ändern (Rechner).*

<p><img src="../bilder/scheduled-send/change-desktop-light.webp" style="width:84%"></p>

</div>

**Planung abbrechen** legt den Newsletter zurück in die Entwürfe. Dort ändern Sie Text oder Empfänger und geben neu
frei. Es gibt bewusst keinen zweiten Weg, einen geplanten Newsletter direkt zu bearbeiten: So geht nie ein
ungeprüfter Stand raus.

<div style="break-inside:avoid">

*Hier prüfen: Ist klar, dass nichts verschickt wird? Links abbrechen, rechts Zeit ändern (Handy).*

<p><img src="../bilder/scheduled-send/cancel-phone-light.webp" style="width:31%"> <img src="../bilder/scheduled-send/change-phone-dark.webp" style="width:31%"></p>

</div>

<div style="break-inside:avoid">

*Hier prüfen: Liste der Versände (Handy, hell und dunkel).*

<p><img src="../bilder/scheduled-send/list-phone-light.webp" style="width:31%"> <img src="../bilder/scheduled-send/list-phone-dark.webp" style="width:31%"></p>

</div>

## 3. Dasselbe für den Assistenten

| Sie sagen zum Assistenten | Was passiert |
| --- | --- |
| „Schick ihn Montag um 8“ | Freigabe mit Uhrzeit, wie heute nur mit dem Code aus der Test-Mail |
| „Doch erst um 10“ oder „jetzt“ | Zeit ändern |
| „Doch nicht schicken“ | Planung abbrechen, zurück in die Entwürfe |
| „Was ist geplant?“ | Liste und Bericht nennen Tag und Uhrzeit |

Uhrzeiten gelten in deutscher Zeit.

## 4. Regeln

- Planen, Ändern und Abbrechen darf, wer heute freigeben darf.
- Die Mails gehen ab der gewählten Zeit in Portionen raus, wie heute.
- Wer sich vor dem Versand abmeldet, bekommt nichts.
- War der Server zur Wunschzeit nicht erreichbar, verschickt er sofort, sobald er wieder läuft. (Anders möglich:
  nach einigen Stunden nicht mehr verschicken und nachfragen.)
- Geht der Mailserver-Wechsel durch den Betreiber dazwischen, wird wie heute angehalten und die Seite sagt es.

## 5. Ihre Fragen

1. **So bauen?** Empfehlung: ja.
2. **Wer bekommt ihn, wenn sich jemand nach der Freigabe neu anmeldet?** Empfehlung: nur wer bei der Freigabe
   dabei war, wie die Zahl auf dem Knopf sagt. Die Alternative (Liste erst zur Versandzeit bilden) nimmt
   Neuanmeldungen mit, die Zahl kann dann abweichen.

## Anhang für den Bau (technisch)

- Kleinster Weg: Die Freigabe läuft wie heute, die Zustellungen bekommen als `next_attempt_at` die Wunschzeit; neue
  Spalte `campaigns.scheduled_at` (nullable). Status bleibt `approved`, ein Rückweg auf das alte Abbild verschickt
  damit weiterhin zur richtigen Zeit. „Geplant“ = `approved`, `scheduled_at` in der Zukunft, noch nichts verschickt.
- Abbrechen: Zustellungen löschen, zurück auf `draft`, Testcode verwerfen, Protokolleintrag. Nur solange nichts
  verschickt ist; danach gibt es wie heute „Anhalten“.
- Zeit ändern: `scheduled_at` und `next_attempt_at` in einer Transaktion, gegen den laufenden Versand gesperrt.
- `wartende_wecken` und die Wiederholungslogik dürfen geplante Zustellungen nicht vorziehen (Test).
- Web: `POST campaigns/{id}/release` mit `send_at` (mit Zeitzonenversatz), neu `…/schedule` und `…/cancel`. MCP:
  `freigeben` mit `send_at` (ohne Versatz: Europe/Berlin), neu `send_reschedule` und `send_cancel`.
- Übersicht und Listen zeigen „geplant für …“ statt „freigegeben“; Protokoll nennt Planen, Ändern, Abbrechen.
- Tests: E2E mit MariaDB und Mailpit (vor der Zeit keine Mail, danach genau eine je Person; ändern; abbrechen;
  Abmeldung dazwischen; MCP), Browser-Test für die Oberfläche hell/dunkel, Handy/Rechner.
