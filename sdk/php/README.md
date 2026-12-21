# PHP-Bibliothek: Newsletter-Anmeldung und Vormerkung über den Server der Website

Der Leser füllt das Newsletter-Formular auf der Website aus; der Server der Website reicht die Anmeldung an das
Newsletter-System weiter. Der Leser sieht die Adresse des Newsletter-Systems nie.

- **Schlüssel:** Jede Anfrage ist mit einem gemeinsamen Schlüssel signiert (HMAC-SHA256 über Zeit und Inhalt).
- **Leser-IP:** Die IP des Lesers geht mit. Das Newsletter-System drosselt mit ihr und speichert sie als
  Einwilligungsnachweis, nicht die des Website-Servers.
- **Sicherheitsprüfung:** Ist am Formular Cloudflare Turnstile oder der Schutz vor automatischen Anmeldungen an, zeigt
  das Formular dessen Widget; das Newsletter-System prüft die Antwort selbst. Ohne Prüfung gibt es nichts davon.
- Danach Double-Opt-in: Der Leser bekommt eine Mail mit Bestätigungs-Link.

PHP ab 8.2 mit `curl`, `json` und `mbstring`; keine weiteren Abhängigkeiten.

## Einrichten

1. In der Verwaltung unter „Einstellungen“ → „Adresse in E-Mails“ → Weg „Über Ihre Website (SDK)“ die
   Schlüsseldatei erzeugen. Turnstile gehört zum Formular: Site Key und Secret Key des Widgets tragen Sie unter
   „Formulare“ am jeweiligen Formular ein (in Cloudflare unter Turnstile beim Widget). `submitForm` prüft mit dem
   Secret Key des Formulars; `subscribe` und `preregister` tun das, wenn Sie als letzten Parameter `form` die
   Kennung des Formulars übergeben, sonst mit dem früheren, für den ganzen Kunden gespeicherten Schlüssel.
   Eine unbekannte oder fremde Kennung wird abgelehnt (kein stiller Rückfall). Wer das Geheimnis für diese beiden
   Aufrufe ändern will, muss die Kennung des Formulars mitgeben und dessen Secret Key ändern.
2. Denselben Schlüssel auf dem Server der Website in eine Datei **außerhalb** des Web-Verzeichnisses legen,
   nur für den Besitzer lesbar:

   ```sh
   install -m 600 /dev/null /path/outside/webroot/newsletter-key   # dann Schlüssel hineinschreiben
   ```

3. Den Ordner `sdk/php/src` auf den Server der Website kopieren (oder per Composer, Namensraum `Newsletter\`).

## Verwenden

```php
<?php
require __DIR__ . '/newsletter-sdk/src/autoload.php';

use Newsletter\Client;
use Newsletter\Exception\NewsletterException;
use Newsletter\Key;

$client = new Client(
    'https://newsletter.example.org',
    Key::fromFile('/path/outside/webroot/newsletter-key'),
    // Nur falls vor dem Website-Server ein eigener Reverse-Proxy steht, der die Leser-IP setzt:
    // trustedProxies: ['10.0.0.0/8'], proxyHeader: 'X-Real-IP',
);

try {
    $e = $client->subscribe(
        (string)($_POST['email'] ?? ''),
        isset($_POST['consent']),
        (string)($_POST['cf-turnstile-response'] ?? ''),   // nur mit Turnstile; sonst ''
        source: 'website',
        honeypot: (string)($_POST['website'] ?? ''),   // verstecktes Feld; Programme füllen es aus
    );
    if ($e->ok && $e->immediate) {
        // „Vielen Dank, Ihre Anmeldung ist eingegangen.“ Es ist keine Bestätigung nötig (siehe unten).
    } elseif ($e->ok) {
        // „Danke! Bitte schauen Sie in Ihr Postfach.“
    } else {
        // $e->message dem Leser zeigen; $e->field nennt das Feld (email, consent, turnstile)
    }
} catch (NewsletterException $x) {
    error_log('Newsletter: ' . $x->getMessage());
    // „Die Anmeldung ist gerade nicht möglich. Bitte versuchen Sie es später noch einmal.“
}
```

Hat der Newsletter mehrere Listen, wählt `newsletter:` einen davon über seine Kennung (z. B. `newsletter: 'rezepte'`).
Ohne Angabe gilt wie bisher der Standard-Newsletter. Eine unbekannte oder nicht öffentliche Kennung lehnt das
Newsletter-System ab (`RejectedException`, 404).

Die IP des Lesers kommt ohne Angabe aus `$_SERVER['REMOTE_ADDR']`. Eine Kopfzeile wie `X-Forwarded-For` zählt
nur, wenn `REMOTE_ADDR` in `trustedProxies` liegt; sonst könnte jeder Leser eine fremde IP vortäuschen.
Mit `readerIp:` lässt sie sich auch direkt übergeben.

## Ein Formular aus der Verwaltung einbauen

Wählen Sie unter „Formulare“ die Anbindung „PHP-SDK“. Der Code-Dialog enthält die vollständige Datei
`signup.php` für den öffentlichen Webordner Ihrer Website. Das Beispiel lädt die Bibliothek aus
`newsletter-sdk/src` neben dem öffentlichen Ordner und liest den Website-Schlüssel aus der
Serverumgebung (`NEWSLETTER_WEBSITE_KEY`).

In einem bestehenden PHP-Handler können Sie denselben Aufruf verwenden. Die Formular-ID steht im
Code-Dialog. Geben Sie den auf Ihrer Seite angezeigten Einwilligungstext mit:

```php
$result = $client->submitForm($formId, $email, $consent, $consentText, $answer, $honeypot);
```

`$answer` ist die Antwort der Sicherheitsprüfung des Formulars; aus welchem Formularfeld sie kommt, zeigt die Datei
im Code-Dialog. Hat das Formular keine Prüfung, übergeben Sie `''`.

`ok` zeigt einen angenommenen Eintrag an. `immediate` ist bei einem Formular ohne Bestätigungs-Mail
wahr. Bei einem abgelehnten Eintrag ist `message` der Text für die Person auf der Website. Stellen Sie
in der Verwaltung zuerst eine Testadresse ein. Sobald der Testeintrag bestätigt ist, können Sie das
Formular für alle freischalten. Die eingebundene Datei bleibt dabei dieselbe.

## Vormerken (Interessentenliste)

Jemand kann sich für ein Angebot vormerken lassen, ohne den Newsletter zu bestellen. Den Tag legt man vorher in der
Verwaltung an; seine Kennung steht im Aufruf. Die Texte des Formulars (Einwilligung, Datenschutzhinweis) stellt die
Website selbst. Sie übergibt, welcher Version der Leser zugestimmt hat; das Newsletter-System speichert das als
Nachweis.

```php
$e = $client->preregister(
    'TAG_ID',
    (string)($_POST['email'] ?? ''),
    isset($_POST['consent']),
    'CONSENT_VERSION',                    // Version der angezeigten Einwilligung
    (string)($_POST['cf-turnstile-response'] ?? ''),   // nur mit Turnstile; sonst ''
    consentText: 'CONSENT_TEXT',   // der angezeigte Wortlaut
    source: 'website',
    honeypot: (string)($_POST['website'] ?? ''),
);
```

Ergebnisse und Ausnahmen sind dieselben wie beim Anmelden. Erst der Klick in der Bestätigungs-Mail setzt den Tag,
außer die Bestätigungs-Mail ist für diesen Tag abgeschaltet (`$e->immediate`, siehe unten).

Auch bei `ok = true` geht nicht immer eine Mail raus:

- Die Adresse hat diesen Tag schon selbst bestätigt und sich nicht ausgetragen.
- Für diese Adresse und diesen Tag ist noch eine Anfrage offen, deren Mail vor weniger als 15 Minuten rausging.
- Die Gesamtgrenze für Bestätigungs-Mails je Stunde ist erreicht.
- Das versteckte Feld (Honeypot) war gefüllt.
- Im Newsletter-System ist kein Mailserver eingerichtet.

Die Antwort ist jedes Mal dieselbe, damit niemand erfährt, ob eine Adresse bekannt ist. Beim Ausprobieren also eine
neue Adresse nehmen oder 15 Minuten warten.

Ein unbekannter Tag, und ein Newsletter-System ohne diesen Weg, geben eine `RejectedException` (404).

## Ohne Bestätigungs-Mail

Die Bestätigungs-Mail lässt sich in der Verwaltung je Formular abschalten (Newsletter-Anmeldung und jeder Tag;
Vorgabe an). Dann gilt der Eintrag sofort, es geht keine Mail raus, und `$e->immediate` ist `true`. Zeigen Sie in diesem
Fall keinen Hinweis auf das Postfach als Bedingung.

`immediate` beschreibt nur die Einstellung des Formulars, nie die Adresse. Wer sich früher abgemeldet oder ausgetragen
hat, bekommt trotzdem die Bestätigungs-Mail und ist erst nach dem Klick wieder dabei. Ein Satz wie „Haben Sie sich
früher abgemeldet, finden Sie eine E-Mail in Ihrem Postfach.“ deckt das ab.

## Ergebnisse und Fehler

| Fall | Ergebnis |
|---|---|
| Angenommen (auch: Adresse schon angemeldet, Honeypot gefüllt) | `Result` mit `ok = true` |
| Eingabe falsch oder Turnstile nicht bestanden | `ok = false`, `field` und `message` für den Leser |
| Zu viele Versuche, Turnstile oder Newsletter-System gerade gestört | `ok = false`, `message` für den Leser |
| Schlüssel falsch, Uhr des Servers mehr als 5 Minuten daneben, Weg im Newsletter-System aus | `RejectedException` |
| Adresse, Schlüssel oder Leser-IP falsch eingerichtet | `ConfigurationException` |
| Newsletter-System nicht erreichbar | `TransportException` |

Alle Ausnahmen erben von `NewsletterException`.

## Protokoll

`POST <Adresse>/api/website/subscribe` mit JSON
`{"email", "consent", "website", "source", "reader_ip", "turnstile"}` (dazu optional `"newsletter"` und `"form"`) und den Kopfzeilen
`X-Newsletter-Time: <Unix-Sekunden>` und `X-Newsletter-Signature: v1=<hex>`, wobei `<hex>` HMAC-SHA256 mit dem
Schlüssel über `"v1\n<Zeit>\n<Inhalt>"` ist.

Vormerken: `POST <Adresse>/api/website/preregister` mit JSON `{"tag", "email", "consent",
"consent_version", "consent_text", "website", "source", "reader_ip", "turnstile"}` (dazu optional `"form"`) und denselben
Kopfzeilen.

Antworten: `{"result": "accepted", "immediate": …}`, bei Ablehnung `{"error": …, "field": …}`.

**Umstieg von 0.11.1 und älter:** Das Newsletter-System nimmt die früheren Namen weiter an (Wege `anmelden` und
`interesse`, Kopfzeilen `X-Newsletter-Zeit`/`-Signatur`, Antworten wie bisher), eine schon eingebaute Bibliothek läuft
also weiter. Wer die Bibliothek neu kopiert, passt die Aufrufe an: `anmelden` → `subscribe`, `vormerken` →
`preregister`, `Schluessel::ausDatei` → `Key::fromFile`, `sofort`/`feld`/`meldung` → `immediate`/`field`/`message`.

## Tests

```sh
php sdk/php/tests/client_test.php   # ohne Netz, Teil von make test
```

Der E2E-Test `p_php_bibliothek_der_website_meldet_mit_schluessel_und_turnstile_an` (`make e2e`) ruft die
Bibliothek als Prozess gegen das laufende Programm auf, `v_interessentenliste_mit_double_opt_in_bis_zum_austragen`
ebenso für `preregister()`.
