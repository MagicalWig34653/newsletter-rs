# Rechte je Newsletter in der Verwaltung (Stufe E, 11.12.2026)

Gruppen → „Gruppen und Rechte“, Kunde mit zwei Newsletter („Newsletter 1“, „Rezepte & Tipps“). Bilder der echten
Oberfläche aus `make bilder-verwaltung`, hell und dunkel, Desktop (1280 px) und Handy (390 px). Rote Markierung = das
Neue. Mit nur einem Newsletter gibt es die Auswahl und die Trennung der Rechte nicht (Browser-Test in
`e2e/verwaltung.mjs`).

## 0. Zwei neue Rechte (17.12.2026)

![Neue Rechte, hell, Desktop](../bilder/verwaltung/gruppen-newsletter-rechte-hell.png)

![Neue Rechte, hell, Handy](../bilder/verwaltung/gruppen-newsletter-rechte-hell-handy.png)

![Neue Rechte, dunkel, Desktop](../bilder/verwaltung/gruppen-newsletter-rechte-dunkel.png)

![Neue Rechte, dunkel, Handy](../bilder/verwaltung/gruppen-newsletter-rechte-dunkel-handy.png)

*Hier prüfen (rot umrandet):* „Name eines Newsletters im Chat ändern“ gilt je Newsletter, „Kennung (Kurzname) eines Newsletters im Chat ändern“ für
den ganzen Kunden.

## 1. „Alle Newsletter“ (Vorgabe)

![Gruppe gilt für alle Newsletter, hell, Desktop](../bilder/verwaltung/gruppen-newsletter-alle-hell.png)

![Gruppe gilt für alle Newsletter, hell, Handy](../bilder/verwaltung/gruppen-newsletter-alle-hell-handy.png)

![Gruppe gilt für alle Newsletter, dunkel, Desktop](../bilder/verwaltung/gruppen-newsletter-alle-dunkel.png)

![Gruppe gilt für alle Newsletter, dunkel, Handy](../bilder/verwaltung/gruppen-newsletter-alle-dunkel-handy.png)

**Gruppe gilt für alle Newsletter.** *Hier prüfen:* die Auswahl „Newsletter“ steht oben in jeder Gruppe; „Alle Newsletter, auch später angelegte“ ist gewählt, die Kästchen sind gesperrt und angehakt. Darunter getrennt: Rechte je Newsletter und Rechte für den ganzen Kunden; unten der Satz, was Mitglieder sehen.

## 2. Gruppe nur für „Rezepte & Tipps“

![Gruppe nur für „Rezepte & Tipps“, hell, Desktop](../bilder/verwaltung/gruppen-newsletter-auswahl-hell.png)

![Gruppe nur für „Rezepte & Tipps“, hell, Handy](../bilder/verwaltung/gruppen-newsletter-auswahl-hell-handy.png)

![Gruppe nur für „Rezepte & Tipps“, dunkel, Desktop](../bilder/verwaltung/gruppen-newsletter-auswahl-dunkel.png)

![Gruppe nur für „Rezepte & Tipps“, dunkel, Handy](../bilder/verwaltung/gruppen-newsletter-auswahl-dunkel-handy.png)

**Gruppe nur für „Rezepte & Tipps“.** *Hier prüfen:* Adresspflege hat „Nur diese“ mit „Rezepte & Tipps“; der Satz darunter (rot umrandet) nennt, welche Personen die Mitglieder unter „Empfänger“ sehen. Rot umrandet ist auch der Satz der Gruppe „Verwaltung“ rechts bzw. darunter: Er steht dort bei „Alle Newsletter“ („… die Personen aller Newsletter“) und zeigt, dass der Satz je Gruppe wechselt.

## 3. Fehler: kein Newsletter gewählt

![Fehler: kein Newsletter gewählt, hell, Desktop](../bilder/verwaltung/gruppen-newsletter-fehler-hell.png)

![Fehler: kein Newsletter gewählt, hell, Handy](../bilder/verwaltung/gruppen-newsletter-fehler-hell-handy.png)

![Fehler: kein Newsletter gewählt, dunkel, Desktop](../bilder/verwaltung/gruppen-newsletter-fehler-dunkel.png)

![Fehler: kein Newsletter gewählt, dunkel, Handy](../bilder/verwaltung/gruppen-newsletter-fehler-dunkel-handy.png)

**Fehler: kein Newsletter gewählt.** *Hier prüfen:* die rote Zeile „Bitte mindestens einen Newsletter wählen.“ und der gesperrte Knopf „Rechte speichern“.

## 4. Nach dem Speichern

![Nach dem Speichern, hell, Desktop](../bilder/verwaltung/gruppen-newsletter-gespeichert-hell.png)

![Nach dem Speichern, hell, Handy](../bilder/verwaltung/gruppen-newsletter-gespeichert-hell-handy.png)

![Nach dem Speichern, dunkel, Desktop](../bilder/verwaltung/gruppen-newsletter-gespeichert-dunkel.png)

![Nach dem Speichern, dunkel, Handy](../bilder/verwaltung/gruppen-newsletter-gespeichert-dunkel-handy.png)

**Nach dem Speichern.** *Hier prüfen:* die grüne Meldung oben; Rechte und Auswahl wurden in einer Anfrage gespeichert, die Auswahl bleibt nach dem Neuladen.
