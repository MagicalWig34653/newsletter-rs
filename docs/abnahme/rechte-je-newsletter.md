# Rights per newsletter in the administration (stage E, 11.12.2026)

Gruppen → „Gruppen und Rechte“, customer with two newsletters („Newsletter 1“, „Rezepte & Tipps“). Images of the real
UI from `make bilder-verwaltung`, light and dark, desktop (1280 px) and phone (390 px). Red marking = what is
new. With only one newsletter there is neither the selection nor the separation of rights (browser test in
`e2e/verwaltung.mjs`).

## 0. Two new rights (17.12.2026)

![New rights, light, Desktop](../bilder/verwaltung/gruppen-newsletter-rechte-hell.png)

![New rights, light, phone](../bilder/verwaltung/gruppen-newsletter-rechte-hell-handy.png)

![New rights, dark, Desktop](../bilder/verwaltung/gruppen-newsletter-rechte-dunkel.png)

![New rights, dark, phone](../bilder/verwaltung/gruppen-newsletter-rechte-dunkel-handy.png)

*Check here (framed in red):* „Name eines Newsletters im Chat ändern“ applies per newsletter, „Kennung (Kurzname) eines Newsletters im Chat ändern“ to
the whole customer.

## 1. „Alle Newsletter“ (default)

![Group applies to all newsletters, light, Desktop](../bilder/verwaltung/gruppen-newsletter-alle-hell.png)

![Group applies to all newsletters, light, phone](../bilder/verwaltung/gruppen-newsletter-alle-hell-handy.png)

![Group applies to all newsletters, dark, Desktop](../bilder/verwaltung/gruppen-newsletter-alle-dunkel.png)

![Group applies to all newsletters, dark, phone](../bilder/verwaltung/gruppen-newsletter-alle-dunkel-handy.png)

**Group applies to all newsletters.** *Check here:* the selection „Newsletter“ is at the top of every group; „Alle Newsletter, auch später angelegte“ is selected, the checkboxes are locked and ticked. Below, separated: rights per newsletter and rights for the whole customer; at the bottom the sentence on what members see.

## 2. Group only for „Rezepte & Tipps“

![Group only for „Rezepte & Tipps“, light, Desktop](../bilder/verwaltung/gruppen-newsletter-auswahl-hell.png)

![Group only for „Rezepte & Tipps“, light, phone](../bilder/verwaltung/gruppen-newsletter-auswahl-hell-handy.png)

![Group only for „Rezepte & Tipps“, dark, Desktop](../bilder/verwaltung/gruppen-newsletter-auswahl-dunkel.png)

![Group only for „Rezepte & Tipps“, dark, phone](../bilder/verwaltung/gruppen-newsletter-auswahl-dunkel-handy.png)

**Group only for „Rezepte & Tipps“.** *Check here:* Adresspflege has „Nur diese“ with „Rezepte & Tipps“; the sentence below (framed in red) names which persons the members see under „Empfänger“. Also framed in red is the sentence of the group „Verwaltung“ to the right or below: there it is at „Alle Newsletter“ („… die Personen aller Newsletter“) and shows that the sentence changes per group.

## 3. Error: no newsletter selected

![Error: no newsletter selected, light, Desktop](../bilder/verwaltung/gruppen-newsletter-fehler-hell.png)

![Error: no newsletter selected, light, phone](../bilder/verwaltung/gruppen-newsletter-fehler-hell-handy.png)

![Error: no newsletter selected, dark, Desktop](../bilder/verwaltung/gruppen-newsletter-fehler-dunkel.png)

![Error: no newsletter selected, dark, phone](../bilder/verwaltung/gruppen-newsletter-fehler-dunkel-handy.png)

**Error: no newsletter selected.** *Check here:* the red line „Bitte mindestens einen Newsletter wählen.“ and the locked button „Rechte speichern“.

## 4. After saving

![After saving, light, Desktop](../bilder/verwaltung/gruppen-newsletter-gespeichert-hell.png)

![After saving, light, phone](../bilder/verwaltung/gruppen-newsletter-gespeichert-hell-handy.png)

![After saving, dark, Desktop](../bilder/verwaltung/gruppen-newsletter-gespeichert-dunkel.png)

![After saving, dark, phone](../bilder/verwaltung/gruppen-newsletter-gespeichert-dunkel-handy.png)

**After saving.** *Check here:* the green message at the top; rights and selection were saved in one request, the selection remains after reloading.
