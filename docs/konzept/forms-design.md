# Formulare: eine Vorlage, ein Schnipsel (Entwurf A, 24.12.2026)

Karte 656D40E8. **Noch nichts gebaut.** Die Bilder zeigen die echte Verwaltung im neuen Aussehen „Laborglas“
(Stand des Zweigs zu 1.0.0) mit erfundenen Daten und vorübergehend eingesetzten Entwurfsteilen. Aufgenommen auf einem
Testrechner: Schrift ist Inter, auf Apple-Geräten erscheint die Systemschrift. Die „Website“ in der Vorschau ist
erfunden.

## Ihre Entscheidung

Jede Frage lässt sich einzeln beantworten. Der Vorschlag steht zuerst.

| Frage | Vorschlag und Folge | Andere Wahl und Folge |
|---|---|---|
| A1. So bauen? | **Ja.** Kennung nur noch an einer Stelle, Vorlage mit Vorschau, alte Schnipsel laufen weiter. | Nein oder Änderungen: bitte am Bild nennen. |
| A2. Wie kommt das Aussehen Ihrer Website in die Vorschau? | **Adresse einer Seite eintragen**, das System holt deren CSS (nur erlaubte Websites). Folge: Was die Seite erst per Skript oder hinter einer Anmeldung lädt, fehlt; dafür gibt es A3. | Nur neutrale Vorschau: weniger Bau, sie sieht aber anders aus als Ihre Seite. |
| A3. „Auf der echten Seite ansehen“ per befristetem Link bauen? | **Ja.** 1 Stunde gültig, nur wer den Link öffnet, sieht den Entwurf. Geht nur mit dem neuen Schnipsel. | Nein: Es bleibt die Vorschau in der Verwaltung. |
| A4. Eigenes Recht „Formular-HTML bearbeiten“? (Vorschlag der Karte) | **Ja.** Wer Formulare verwaltet, darf nicht automatisch HTML ändern, das auf Ihrer Website läuft. | Recht „Newsletter verwalten“ genügt: ein Recht weniger. |
| A5. Ohne Prüfsumme im Schnipsel? (nicht in der Karte) | **Ja:** nur einmal neu einfügen. Folge: Wer unser Newsletter-System übernimmt, kann Code auf der Kunden-Website ausführen. | Mit Prüfsumme: Fremder Code läuft nicht, dafür heißt jede Änderung am Skript: alle Schnipsel neu einfügen. |
| A6. Stil-Angaben im eigenen HTML nur aus fester Liste, kein `<style>`? (Einschränkung zu „HTML direkt bearbeitbar“) | **Ja.** Die Vorlage kann nichts auf Ihrer Seite überdecken; Gestaltung kommt aus dem CSS Ihrer Website (`nl-`Klassen). | Freie Stil-Angaben: mehr Freiheit, aber das Formular kann Teile der Seite verdecken. |
| A7. Woher kommt das Skript? (Vergleich unten, beide Schnipsel auf Seite 2) | **B: vom Newsletter-System.** Zwei Zeilen, Korrekturen kommen ohne neues Einfügen an. | A: Skript bleibt im Schnipsel: nichts wird nachgeladen (A5 entfällt), aber jede Korrektur heißt alle Schnipsel neu einfügen. |

## Wo das Skript liegt: zwei Wege

| | A: Skript bleibt im Schnipsel (wie heute) | B: Skript kommt vom Server (Vorschlag) |
|---|---|---|
| Auf der Website steht | Formular und das ganze Skript | Platzhalter oder Formular und eine Skriptzeile |
| Etwas lädt nicht | Das Skript ist immer da. Ist das Newsletter-System nicht erreichbar, klappt das Absenden nicht und eine Meldung erscheint. | Ohne Skript zeigt der Platzhalter den Link zur Anmeldeseite. Bei „Felder auf der Website“ ist das Formular zu sehen, das Absenden geht ohne Skript nicht. |
| Zwischenspeicher im Browser | Spielt keine Rolle, das Skript ist Teil der Seite. | Skript höchstens 1 Stunde, dann fragt der Browser nach. Vorlage und Texte fragt das Skript bei jedem Aufruf nach, Änderungen erscheinen sofort. |
| Freigaberegeln der Website (CSP) | Skript im Seitencode muss erlaubt sein, dazu Verbindungen zum Newsletter-System. | Skripte und Verbindungen vom Newsletter-System müssen erlaubt sein, Skript im Seitencode nicht. |
| Neue Version | Nur durch neues Einfügen; alte Schnipsel behalten ihre Fehler. | `/embed/v1.js` wird an Ort und Stelle verbessert. Unverträgliche Änderungen bekommen `/embed/v2.js`, v1 bleibt. |

### Die beiden Schnipsel im Vergleich

Beide zeigen dasselbe Formular. Entwurf zum Ansehen, noch nicht gebaut und nicht ausgeführt. Die Bot-Prüfung ist
der Übersicht halber weggelassen.

**Weg A: Das Skript bleibt im Schnipsel.** Die Kennung steht nur in `action`, das Skript sucht seine Formulare
selbst und richtet jedes genau einmal ein.

```html
<form class="nl-form" method="post" action="https://news.example.test/api/ways/7Qk2m9Xc">
  <input class="nl-email" type="email" name="email" required>
  <label class="nl-consent"><input type="checkbox" name="consent" required>
    Ja, ich möchte den Newsletter erhalten. Ich kann mich jederzeit abmelden.</label>
  <button class="nl-submit" type="submit">Eintragen</button>
  <div class="nl-status" role="status"></div>
</form>
<script>
(() => {
  const setUp = () => document.querySelectorAll('form.nl-form[action*="/api/ways/"]').forEach((form) => {
    if (form.dataset.nlReady) return;
    form.dataset.nlReady = "1";
    const status = form.querySelector(".nl-status");
    form.addEventListener("submit", async (event) => {
      event.preventDefault();
      const consent = form.elements.consent;
      const response = await fetch(form.action, {
        method: "POST",
        headers: { "Content-Type": "text/plain" },
        body: JSON.stringify({ email: form.elements.email.value, consent: consent.checked,
          consent_text: consent.parentNode.textContent.trim() }),
      }).catch(() => null);
      status.textContent = response && response.ok
        ? "Danke! Bitte schauen Sie in Ihr Postfach."
        : "Das hat nicht geklappt. Bitte versuchen Sie es später noch einmal.";
      if (response && response.ok) form.reset();
    });
  });
  setUp();
  document.addEventListener("DOMContentLoaded", setUp);
})();
</script>
```

**Weg B: Das Skript kommt vom Server (Vorschlag).** Bei „Felder auf der Website“ bleibt das Formular wie oben, statt
des ganzen Skripts steht dort nur:

```html
<script src="https://news.example.test/embed/v1.js" async></script>
```

Bei „Felder aus dem Newslettersystem“ ist der ganze Schnipsel:

```html
<div data-newsletter-form="7Qk2m9Xc" style="min-height:22rem">
  <a href="https://news.example.test/subscribe">Zum Newsletter anmelden</a></div>
<script src="https://news.example.test/embed/v1.js" async></script>
```

„Felder aus dem Newslettersystem“ gibt es nur mit Weg B.

## So funktioniert es

**Ein Schnipsel, Kennung einmal.** Bei „Felder aus dem Newslettersystem“ steht auf der Website nur ein Platzhalter
mit der Kennung und eine Skriptzeile. Bei „Felder auf der Website“ steht die Kennung nur in `action`; das Skript
findet die Formulare selbst und vergibt nötige IDs beim Laden. Die angepassten Formulare bei Kunden bleiben
unverändert, auf keiner Kundenseite wird etwas geändert. Klassen, Meldungen, Barrierefreiheit, Torwache und Turnstile
bleiben wie heute.

**Mehrere Formulare auf einer Seite.** Eine Skriptzeile je Seite reicht. Wird sie mehrfach oder an anderer Stelle
eingefügt, richtet sich jedes Formular trotzdem genau einmal ein. Später eingefügte Formulare (zum Beispiel in einem
aufklappenden Fenster) erkennt das Skript. Die Bot-Prüfung lädt nur einmal je Seite. Beim Bau wird mit 1, 3 und
nachträglich eingefügten Formularen getestet.

**Kein Seitensprung.** Der Platzhalter hält schon vor dem Laden die Höhe des Formulars frei (Mindesthöhe aus der
veröffentlichten Vorlage, getrennt für schmale und breite Bildschirme).

**Ohne JavaScript oder wenn der Server nicht erreichbar ist** steht im Platzhalter ein Link „Zum Newsletter
anmelden“ auf die Anmeldeseite. Er steht fest im Schnipsel und ist auch ohne Skript da. Ist das Newsletter-System
selbst nicht erreichbar, öffnet auch dieser Link nichts; die übrige Website läuft normal.

**Einwilligungstext je Formular.** Heute steht er fest im Programm (je nach Formular mit oder ohne Tag einer von zwei
Sätzen). Neu ist er ein Feld unter „Formular bearbeiten“, vorbelegt mit dem heutigen Satz, als reiner Text. Er ersetzt
`{{consent_text}}` und wird mit jeder Anmeldung so gespeichert, wie er angezeigt wurde. Auf der Website gilt ein
geänderter Text erst mit dem neuen Code.

**Alte Schnipsel** laufen unverändert weiter. In der Liste steht je Formular, ob noch der alte Code eingebaut ist. Als
neu gilt ein Formular, sobald der neue Code einmal nachgefragt hat; bis dahin wirken Vorlage und Texte dort nicht.

**PHP-Variante (geprüft am heutigen Code):** Die Kennung steht dort an mehreren Stellen (Formular-ID, Meldezeile,
Skript, `submitForm`). Beim Bau steht sie nur noch einmal oben in der Datei, alles Weitere leitet sich davon ab.
Schon eingebaute PHP-Seiten laufen weiter. Die Vorlage wirkt nicht auf PHP-Seiten; sie gelten als „Felder auf der
Website“.

![Weg zur Vorlage](../bilder/forms-design/13-forms-entry.webp)

![Formular bearbeiten](../bilder/forms-design/5-form-settings.webp)

![Code für die Website](../bilder/forms-design/6-embed-code.webp)

![Felder auf der Website](../bilder/forms-design/15-fixed-code.webp)

![Bearbeiten und Code auf Tablet und Handy](../bilder/forms-design/19-devices-forms.webp)

## Vorlage bearbeiten

Eine Vorlage je Newsletter, erreichbar über „Formulare“, Karte über der Liste. Platzhalter je Formular:
`{{heading}}`, `{{button_label}}`, `{{consent_text}}`, `{{privacy_url}}`. Ein Formular darf abweichen („Eigene
Vorlage“) und mit „Wieder die Vorlage verwenden“ zurück; das eigene HTML bleibt gespeichert. Bestehende Formulare
bleiben auf „Felder auf der Website“.

**Veröffentlichen** geht nur mit E-Mail-Feld, Einwilligung, Knopf und Meldezeile; ist ein Datenschutz-Link
eingetragen, gehört auch er dazu. Sonst sagt der Editor, was fehlt. Vorher steht da, welche Formulare sich sofort ändern (nur die
mit neuem Code) und welche nicht (alter Code oder eigene Vorlage). Für ein Formular mit altem Code gibt es „Auf der
echten Seite ansehen“ nicht; die Verwaltung sagt das und zeigt den neuen Code. Während einer Rückfrage sind die übrigen
Knöpfe ausgeblendet.
Frühere Fassungen lassen sich als Entwurf wiederherstellen. Der angezeigte Einwilligungstext wird mit der Anmeldung
gespeichert.

![HTML-Vorlage mit Vorschau](../bilder/forms-design/4-form-template.webp)

![Eigene Vorlage](../bilder/forms-design/14-own-template.webp)

![Wieder die Vorlage verwenden](../bilder/forms-design/24-remove-own-template.webp)

![Veröffentlichen, Vorherige Version, ohne Recht](../bilder/forms-design/28-publish-versions.webp)

![Laden, Fehler, Verwerfen](../bilder/forms-design/18-template-states.webp)

## Vorschau (gehört in die erste Fassung)

- Live neben dem HTML: ändert sich beim Tippen. Auswahl des Formulars, Umschalter Handy/Rechner und Leer/Fehler/
  Gesendet. Am Handy zwei Reiter „HTML“ und „Vorschau“.
- Aussehen der Website: Adresse einer Seite eintragen, der Server holt deren CSS. Nur erlaubte Websites des
  Newsletters, keine internen Adressen (auch nicht über Weiterleitungen), Größe und Zeit begrenzt. Klappt es nicht
  oder fehlt die Adresse, steht das deutlich an der Vorschau.
- Die Vorschau läuft abgeschottet, verschickt nichts, trägt niemanden ein und zählt nicht in der Statistik.

![Zustände, Handy-Ansicht, Formularwahl](../bilder/forms-design/25-preview-states.webp)

![Aussehen der Website nicht verfügbar](../bilder/forms-design/26-preview-website.webp)

![Auf der echten Seite ansehen](../bilder/forms-design/27-preview-live.webp)

![Dunkel und Tablet](../bilder/forms-design/10-dark-desktop.webp)

## Sicherheit: HTML läuft auf fremden Websites

- Skripte, Ereignis-Attribute (`on…`), `javascript:`, eingebettete Seiten und eigene Formularziele werden auf dem
  Server entfernt oder abgelehnt, beim Speichern und beim Ausliefern. Zieladresse, Spamfalle und Bot-Prüfung setzt das
  System.
- Stil-Angaben nur aus einer festen Liste (Farben, Schrift, Abstände, Rahmen, Breite, Anordnung), kein `position`,
  `z-index`, `transform`, `url()`, keine negativen Werte (Frage A6).
- Texte je Formular werden immer als reiner Text eingesetzt; die Datenschutz-Adresse muss mit `https://` beginnen.
- Ändern nur mit dem Recht (Frage A4), mit Passkey-Bestätigung und Protokolleintrag.
- Größtes Restrisiko: Das Ladeskript kommt von unserem Server und läuft auf der Kunden-Website (Frage A5).
- Sperrt eine Website fremde Skripte, muss die Adresse des Newsletter-Systems dort einmal freigegeben werden.
- Über MCP lässt sich die Vorlage lesen, ändern und zurückholen, mit denselben Rechten, Prüfungen und Protokoll;
  veröffentlicht wird dort nur nach Rückfrage.
- Vor dem Bau kommt eine eigene Sicherheitsprüfung von Vorlage, Ladeskript und CSS-Abruf.
