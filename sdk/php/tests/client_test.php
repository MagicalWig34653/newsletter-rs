<?php
// Einheitentests der PHP-Bibliothek ohne Netz: php sdk/php/tests/client_test.php
declare(strict_types=1);

require __DIR__ . '/../src/autoload.php';

use Newsletter\Client;
use Newsletter\Exception\AbgelehntException;
use Newsletter\Exception\KonfigurationException;
use Newsletter\Exception\TransportException;
use Newsletter\LeserIp;
use Newsletter\Schluessel;
use Newsletter\Signatur;
use Newsletter\Transport;

$fehler = 0;
function pruefe(bool $ok, string $was): void
{
    global $fehler;
    if (!$ok) {
        $fehler++;
        fwrite(STDERR, "FEHLER: $was\n");
    }
}
function wirft(callable $f, string $klasse, string $was): void
{
    try {
        $f();
        pruefe(false, "$was: keine $klasse");
    } catch (Throwable $e) {
        pruefe($e instanceof $klasse, "$was: " . get_class($e) . ' statt ' . $klasse . ' (' . $e->getMessage() . ')');
    }
}

/** Transport-Attrappe: merkt sich die Anfrage und liefert eine feste Antwort. */
final class Attrappe implements Transport
{
    public array $anfragen = [];
    public function __construct(private int $status, private string $body, private bool $weg = false) {}
    public function senden(string $url, array $kopf, string $body, int $timeoutMs): array
    {
        $this->anfragen[] = compact('url', 'kopf', 'body', 'timeoutMs');
        if ($this->weg) {
            throw new TransportException('keine Verbindung');
        }
        return ['status' => $this->status, 'body' => $this->body];
    }
}

const KEY = 'beispiel-schluessel-0123456789abcdef';

// 1. Signatur: gleicher Testvektor wie im Rust-Programm (src/website.rs)
pruefe(
    Signatur::berechne(KEY, 1796454000, '{"email":"leser@example.test"}')
        === 'v1=b11b089c0701d675f805de29315a81e07015da82e08e81105a7c26eece03a1ca',
    'Signatur-Testvektor'
);

// 2. Leser-IP
pruefe(LeserIp::ermitteln(['REMOTE_ADDR' => '198.51.100.7']) === '198.51.100.7', 'REMOTE_ADDR');
pruefe(
    LeserIp::ermitteln(['REMOTE_ADDR' => '198.51.100.7', 'HTTP_X_FORWARDED_FOR' => '203.0.113.9']) === '198.51.100.7',
    'Kopfzeile ohne vertrauten Proxy zählt nicht'
);
pruefe(
    LeserIp::ermitteln(
        ['REMOTE_ADDR' => '10.0.0.2', 'HTTP_X_FORWARDED_FOR' => '203.0.113.66, 198.51.100.8, 10.0.0.3'],
        ['10.0.0.0/8']
    ) === '198.51.100.8',
    'X-Forwarded-For von rechts'
);
pruefe(
    LeserIp::ermitteln(['REMOTE_ADDR' => '10.0.0.2', 'HTTP_X_REAL_IP' => '198.51.100.9'], ['10.0.0.0/8'], 'X-Real-IP')
        === '198.51.100.9',
    'X-Real-IP hinter vertrautem Proxy'
);
pruefe(
    LeserIp::ermitteln(['REMOTE_ADDR' => '10.0.0.2', 'HTTP_X_FORWARDED_FOR' => 'quatsch'], ['10.0.0.0/8']) === '10.0.0.2',
    'ungültige Kette ergibt die Verbindungsadresse'
);
pruefe(
    LeserIp::ermitteln(['REMOTE_ADDR' => '2001:db8::1'], ['2001:db8::/32']) === '2001:db8::1',
    'IPv6 ohne Kopfzeile'
);

// 3. Client
$t = new Attrappe(200, '{"ergebnis":"danke"}');
$c = new Client('https://news.example.test/', Schluessel::ausText(KEY), transport: $t, uhr: fn() => 1796454000);
$e = $c->anmelden('leser@example.test', true, 'token-1', quelle: 'website', leserIp: '198.51.100.10');
pruefe($e->ok && $e->status === 200, 'Erfolg');
$a = $t->anfragen[0];
pruefe($a['url'] === 'https://news.example.test/api/website/anmelden', 'URL: ' . $a['url']);
$daten = json_decode($a['body'], true);
pruefe($daten['leser_ip'] === '198.51.100.10' && $daten['turnstile'] === 'token-1', 'Body mit Leser-IP und Token');
pruefe($daten['einwilligung'] === true && $daten['email'] === 'leser@example.test', 'Body Adresse/Einwilligung');
pruefe(in_array('X-Newsletter-Zeit: 1796454000', $a['kopf'], true), 'Kopf Zeit');
pruefe(in_array('X-Newsletter-Signatur: ' . Signatur::berechne(KEY, 1796454000, $a['body']), $a['kopf'], true), 'Kopf Signatur');
pruefe(in_array('Content-Type: application/json', $a['kopf'], true), 'Kopf JSON');
pruefe(!array_key_exists('newsletter', $daten), 'ohne Angabe kein Feld newsletter (bisherige Aufrufer unverändert)');

// Ein bestimmter Newsletter: Kennung geht signiert mit.
$t = new Attrappe(200, '{"ergebnis":"danke"}');
$c = new Client('https://news.example.test', Schluessel::ausText(KEY), transport: $t, uhr: fn() => 1796454000);
$c->anmelden('leser@example.test', true, 'token-1', leserIp: '198.51.100.10', newsletter: 'rezepte');
$a = $t->anfragen[0];
pruefe((json_decode($a['body'], true)['newsletter'] ?? null) === 'rezepte', 'Body mit Newsletter');
pruefe(in_array('X-Newsletter-Signatur: ' . Signatur::berechne(KEY, 1796454000, $a['body']), $a['kopf'], true), 'Newsletter ist Teil der Signatur');

$_SERVER['REMOTE_ADDR'] = '198.51.100.11';
$t = new Attrappe(200, '{"ergebnis":"danke"}');
(new Client('https://news.example.test', Schluessel::ausText(KEY), transport: $t))->anmelden('l@example.test', true, 't');
pruefe(json_decode($t->anfragen[0]['body'], true)['leser_ip'] === '198.51.100.11', 'Leser-IP aus $_SERVER');

$t = new Attrappe(422, '{"fehler":"Bitte geben Sie eine gültige E-Mail-Adresse ein.","feld":"email"}');
$e = (new Client('https://news.example.test', Schluessel::ausText(KEY), transport: $t))->anmelden('x', true, 't');
pruefe(!$e->ok && $e->feld === 'email' && str_contains($e->meldung, 'gültige'), 'Feldfehler');

$t = new Attrappe(429, '{"fehler":"zuviele"}');
$e = (new Client('https://news.example.test', Schluessel::ausText(KEY), transport: $t))->anmelden('l@example.test', true, 't');
pruefe(!$e->ok && $e->status === 429 && $e->meldung !== '' && $e->meldung !== 'zuviele', 'Drossel mit lesbarer Meldung');

$t = new Attrappe(503, '{"fehler":"Die Prüfung ist gerade nicht erreichbar."}');
$e = (new Client('https://news.example.test', Schluessel::ausText(KEY), transport: $t))->anmelden('l@example.test', true, 't');
pruefe(!$e->ok && $e->status === 503, '503 als Ergebnis für den Leser');

foreach ([401, 404, 400] as $s) {
    $t = new Attrappe($s, '{"fehler":"signatur"}');
    wirft(
        fn() => (new Client('https://news.example.test', Schluessel::ausText(KEY), transport: $t))->anmelden('l@example.test', true, 't'),
        AbgelehntException::class,
        "Status $s"
    );
}
$t = new Attrappe(500, 'kaputt');
wirft(
    fn() => (new Client('https://news.example.test', Schluessel::ausText(KEY), transport: $t))->anmelden('l@example.test', true, 't'),
    TransportException::class,
    'Status 500'
);
$t = new Attrappe(0, '', weg: true);
wirft(
    fn() => (new Client('https://news.example.test', Schluessel::ausText(KEY), transport: $t))->anmelden('l@example.test', true, 't'),
    TransportException::class,
    'keine Verbindung'
);

// Vormerken (Interessentenliste): eigener Weg, gleiche Signatur und Auswertung
$t = new Attrappe(200, '{"ergebnis":"danke"}');
$c = new Client('https://news.example.test/', Schluessel::ausText(KEY), transport: $t, uhr: fn() => 1796454000);
$e = $c->vormerken('kurs', 'leser@example.test', true, 'v1', 'token-2', einwilligungText: 'PLATZHALTER', quelle: 'kursseite', leserIp: '198.51.100.12');
pruefe($e->ok && $e->status === 200, 'Vormerken Erfolg');
$a = $t->anfragen[0];
pruefe($a['url'] === 'https://news.example.test/api/website/interesse', 'Vormerken URL: ' . $a['url']);
pruefe(json_decode($a['body'], true) === [
    'tag' => 'kurs',
    'email' => 'leser@example.test',
    'einwilligung' => true,
    'einwilligung_version' => 'v1',
    'einwilligung_text' => 'PLATZHALTER',
    'website' => '',
    'quelle' => 'kursseite',
    'leser_ip' => '198.51.100.12',
    'turnstile' => 'token-2',
], 'Vormerken Body: ' . $a['body']);
pruefe(in_array('X-Newsletter-Signatur: ' . Signatur::berechne(KEY, 1796454000, $a['body']), $a['kopf'], true), 'Vormerken Signatur');

foreach ([[422, 'einwilligung'], [429, null], [503, null]] as [$s, $feld]) {
    $t = new Attrappe($s, json_encode(['fehler' => 'x', 'feld' => $feld]));
    $e = (new Client('https://news.example.test', Schluessel::ausText(KEY), transport: $t))->vormerken('kurs', 'l@example.test', true, 'v1', 't');
    pruefe(!$e->ok && $e->status === $s && $e->meldung !== '', "Vormerken Status $s als Ergebnis");
}
// 404: unbekannter Tag oder Newsletter-System ohne diesen Weg
foreach ([400, 401, 404] as $s) {
    $t = new Attrappe($s, '{"fehler":"tag"}');
    wirft(
        fn() => (new Client('https://news.example.test', Schluessel::ausText(KEY), transport: $t))->vormerken('kurs', 'l@example.test', true, 'v1', 't'),
        AbgelehntException::class,
        "Vormerken Status $s"
    );
}

// 4. Konfiguration
wirft(fn() => new Client('http://news.example.test', Schluessel::ausText(KEY)), KonfigurationException::class, 'http ohne localhost');
new Client('http://127.0.0.1:8080', Schluessel::ausText(KEY)); // für Tests erlaubt
wirft(fn() => Schluessel::ausText('zu-kurz'), KonfigurationException::class, 'kurzer Schlüssel');
$datei = tempnam(sys_get_temp_dir(), 'nl-key');
file_put_contents($datei, KEY . "\n");
chmod($datei, 0644);
wirft(fn() => Schluessel::ausDatei($datei), KonfigurationException::class, 'Datei für andere lesbar');
chmod($datei, 0600);
$t = new Attrappe(200, '{"ergebnis":"danke"}');
(new Client('https://news.example.test', Schluessel::ausDatei($datei), transport: $t, uhr: fn() => 1796454000))
    ->anmelden('l@example.test', true, 't', leserIp: '198.51.100.12');
pruefe(
    in_array('X-Newsletter-Signatur: ' . Signatur::berechne(KEY, 1796454000, $t->anfragen[0]['body']), $t->anfragen[0]['kopf'], true),
    'Schlüssel aus Datei ohne Zeilenende'
);
unlink($datei);
wirft(
    fn() => (new Client('https://news.example.test', Schluessel::ausText(KEY)))->anmelden('l@example.test', true, 't', leserIp: 'kein-ip'),
    KonfigurationException::class,
    'ungültige Leser-IP'
);

if ($fehler > 0) {
    fwrite(STDERR, "$fehler Prüfung(en) fehlgeschlagen\n");
    exit(1);
}
echo "PHP-Bibliothek: alle Prüfungen grün\n";
