<?php
// Unit tests of the PHP library without network: php sdk/php/tests/client_test.php
declare(strict_types=1);

require __DIR__ . '/../src/autoload.php';

use Newsletter\Client;
use Newsletter\Exception\ConfigurationException;
use Newsletter\Exception\RejectedException;
use Newsletter\Exception\TransportException;
use Newsletter\Key;
use Newsletter\ReaderIp;
use Newsletter\Signature;
use Newsletter\Transport;

$failures = 0;
function check(bool $ok, string $what): void
{
    global $failures;
    if (!$ok) {
        $failures++;
        fwrite(STDERR, "FAILED: $what\n");
    }
}
function throws(callable $f, string $class, string $what): void
{
    try {
        $f();
        check(false, "$what: no $class");
    } catch (Throwable $e) {
        check($e instanceof $class, "$what: " . get_class($e) . ' instead of ' . $class . ' (' . $e->getMessage() . ')');
    }
}

/** Transport double: remembers the request and returns a fixed answer. */
final class FakeTransport implements Transport
{
    public array $requests = [];
    public function __construct(private int $status, private string $body, private bool $down = false) {}
    public function send(string $url, array $headers, string $body, int $timeoutMs): array
    {
        $this->requests[] = compact('url', 'headers', 'body', 'timeoutMs');
        if ($this->down) {
            throw new TransportException('no connection');
        }
        return ['status' => $this->status, 'body' => $this->body];
    }
}

const KEY = 'beispiel-schluessel-0123456789abcdef';
const BASE = 'https://news.example.test';
const ACCEPTED = '{"result":"accepted"}';

function client(Transport $t, string $base = BASE): Client
{
    return new Client($base, Key::fromText(KEY), transport: $t, clock: fn() => 1796454000);
}

// 1. Signature: same test vector as in the Rust program (src/website.rs)
check(
    Signature::compute(KEY, 1796454000, '{"email":"leser@example.test"}')
        === 'v1=b11b089c0701d675f805de29315a81e07015da82e08e81105a7c26eece03a1ca',
    'signature test vector'
);

// 2. Reader IP
check(ReaderIp::detect(['REMOTE_ADDR' => '198.51.100.7']) === '198.51.100.7', 'REMOTE_ADDR');
check(
    ReaderIp::detect(['REMOTE_ADDR' => '198.51.100.7', 'HTTP_X_FORWARDED_FOR' => '203.0.113.9']) === '198.51.100.7',
    'header without trusted proxy does not count'
);
check(
    ReaderIp::detect(
        ['REMOTE_ADDR' => '10.0.0.2', 'HTTP_X_FORWARDED_FOR' => '203.0.113.66, 198.51.100.8, 10.0.0.3'],
        ['10.0.0.0/8']
    ) === '198.51.100.8',
    'X-Forwarded-For from the right'
);
check(
    ReaderIp::detect(['REMOTE_ADDR' => '10.0.0.2', 'HTTP_X_REAL_IP' => '198.51.100.9'], ['10.0.0.0/8'], 'X-Real-IP')
        === '198.51.100.9',
    'X-Real-IP behind a trusted proxy'
);
check(
    ReaderIp::detect(['REMOTE_ADDR' => '10.0.0.2', 'HTTP_X_FORWARDED_FOR' => 'quatsch'], ['10.0.0.0/8']) === '10.0.0.2',
    'invalid chain gives the connection address'
);
check(
    ReaderIp::detect(['REMOTE_ADDR' => '2001:db8::1'], ['2001:db8::/32']) === '2001:db8::1',
    'IPv6 without header'
);

// 3. Client
$t = new FakeTransport(200, ACCEPTED);
$r = client($t, BASE . '/')->subscribe('leser@example.test', true, 'token-1', source: 'website', readerIp: '198.51.100.10');
check($r->ok && $r->status === 200, 'success');
check($r->immediate === false, 'default: confirmation mail is on its way');
$immediate = client(new FakeTransport(200, '{"result":"accepted","immediate":true}'));
check($immediate->subscribe('leser@example.test', true, 't', readerIp: '198.51.100.10')->immediate === true, 'confirmed at once');
check($immediate->preregister('kurs', 'leser@example.test', true, 'v1', 't', readerIp: '198.51.100.10')->immediate === true, 'preregistered at once');
$a = $t->requests[0];
check($a['url'] === BASE . '/api/website/subscribe', 'URL: ' . $a['url']);
$data = json_decode($a['body'], true);
check($data['reader_ip'] === '198.51.100.10' && $data['turnstile'] === 'token-1', 'body with reader IP and token');
check($data['consent'] === true && $data['email'] === 'leser@example.test', 'body address and consent');
check(in_array('X-Newsletter-Time: 1796454000', $a['headers'], true), 'time header');
check(in_array('X-Newsletter-Signature: ' . Signature::compute(KEY, 1796454000, $a['body']), $a['headers'], true), 'signature header');
check(in_array('Content-Type: application/json', $a['headers'], true), 'JSON header');
check(!array_key_exists('newsletter', $data), 'without a choice no newsletter field (existing callers unchanged)');

// A given newsletter: its key is part of the signed body.
$t = new FakeTransport(200, ACCEPTED);
client($t)->subscribe('leser@example.test', true, 'token-1', readerIp: '198.51.100.10', newsletter: 'rezepte');
$a = $t->requests[0];
check((json_decode($a['body'], true)['newsletter'] ?? null) === 'rezepte', 'body with newsletter');
check(in_array('X-Newsletter-Signature: ' . Signature::compute(KEY, 1796454000, $a['body']), $a['headers'], true), 'newsletter is signed');

$_SERVER['REMOTE_ADDR'] = '198.51.100.11';
$t = new FakeTransport(200, ACCEPTED);
client($t)->subscribe('l@example.test', true, 't');
check(json_decode($t->requests[0]['body'], true)['reader_ip'] === '198.51.100.11', 'reader IP from $_SERVER');

$t = new FakeTransport(422, '{"error":"Bitte geben Sie eine gültige E-Mail-Adresse ein.","field":"email"}');
$r = client($t)->subscribe('x', true, 't');
check(!$r->ok && $r->field === 'email' && str_contains($r->message, 'gültige'), 'field error');

$r = client(new FakeTransport(429, '{"error":"rate_limited"}'))->subscribe('l@example.test', true, 't');
check(!$r->ok && $r->status === 429 && $r->message !== '' && $r->message !== 'rate_limited', 'throttle with readable message');

$r = client(new FakeTransport(503, '{"error":"Die Prüfung ist gerade nicht erreichbar."}'))->subscribe('l@example.test', true, 't');
check(!$r->ok && $r->status === 503, '503 as a result for the reader');

foreach ([401, 404, 400] as $s) {
    throws(fn() => client(new FakeTransport($s, '{"error":"signature"}'))->subscribe('l@example.test', true, 't'), RejectedException::class, "status $s");
}
throws(fn() => client(new FakeTransport(500, 'broken'))->subscribe('l@example.test', true, 't'), TransportException::class, 'status 500');
throws(fn() => client(new FakeTransport(0, '', down: true))->subscribe('l@example.test', true, 't'), TransportException::class, 'no connection');

// Forms of the administration
$t = new FakeTransport(200, '{"ok":true,"immediate":false}');
$form = client($t)->submitForm('abc', 'l@example.test', true, 'Ja', readerIp: '198.51.100.12');
check($form === ['ok' => true, 'immediate' => false, 'message' => ''], 'form result');
check($t->requests[0]['url'] === BASE . '/api/website/forms', 'form URL');

// Preregistration (interest list): own path, same signature and evaluation
$t = new FakeTransport(200, ACCEPTED);
$r = client($t, BASE . '/')->preregister('kurs', 'leser@example.test', true, 'v1', 'token-2', consentText: 'PLATZHALTER', source: 'kursseite', readerIp: '198.51.100.12');
check($r->ok && $r->status === 200, 'preregistration success');
$a = $t->requests[0];
check($a['url'] === BASE . '/api/website/preregister', 'preregistration URL: ' . $a['url']);
check(json_decode($a['body'], true) === [
    'tag' => 'kurs',
    'email' => 'leser@example.test',
    'consent' => true,
    'consent_version' => 'v1',
    'consent_text' => 'PLATZHALTER',
    'website' => '',
    'source' => 'kursseite',
    'reader_ip' => '198.51.100.12',
    'turnstile' => 'token-2',
], 'preregistration body: ' . $a['body']);
check(in_array('X-Newsletter-Signature: ' . Signature::compute(KEY, 1796454000, $a['body']), $a['headers'], true), 'preregistration signature');

foreach ([[422, 'consent'], [429, null], [503, null]] as [$s, $field]) {
    $t = new FakeTransport($s, json_encode(['error' => 'x', 'field' => $field]));
    $r = client($t)->preregister('kurs', 'l@example.test', true, 'v1', 't');
    check(!$r->ok && $r->status === $s && $r->message !== '', "preregistration status $s as result");
}
// 404: unknown tag, or a newsletter system without this path
foreach ([400, 401, 404] as $s) {
    throws(fn() => client(new FakeTransport($s, '{"error":"tag"}'))->preregister('kurs', 'l@example.test', true, 'v1', 't'), RejectedException::class, "preregistration status $s");
}

// 4. Configuration
throws(fn() => new Client('http://news.example.test', Key::fromText(KEY)), ConfigurationException::class, 'http without localhost');
new Client('http://127.0.0.1:8080', Key::fromText(KEY)); // allowed for tests
throws(fn() => Key::fromText('too-short'), ConfigurationException::class, 'short key');
$file = tempnam(sys_get_temp_dir(), 'nl-key');
file_put_contents($file, KEY . "\n");
chmod($file, 0644);
throws(fn() => Key::fromFile($file), ConfigurationException::class, 'file readable for others');
chmod($file, 0600);
$t = new FakeTransport(200, ACCEPTED);
(new Client(BASE, Key::fromFile($file), transport: $t, clock: fn() => 1796454000))
    ->subscribe('l@example.test', true, 't', readerIp: '198.51.100.12');
check(
    in_array('X-Newsletter-Signature: ' . Signature::compute(KEY, 1796454000, $t->requests[0]['body']), $t->requests[0]['headers'], true),
    'key from file without line ending'
);
unlink($file);
throws(fn() => client(new FakeTransport(200, ACCEPTED))->subscribe('l@example.test', true, 't', readerIp: 'no-ip'), ConfigurationException::class, 'invalid reader IP');

if ($failures > 0) {
    fwrite(STDERR, "$failures check(s) failed\n");
    exit(1);
}
echo "PHP library: all checks passed\n";
