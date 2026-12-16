<?php
// Treiber für den E2E-Test (tests/e2e.rs): spielt den Server der Website.
// Aufruf: php e2e_anmelden.php BASIS-URL SCHLUESSEL-DATEI E-MAIL REMOTE_ADDR TURNSTILE-TOKEN [NEWSLETTER]
// Ausgabe: JSON mit dem Ergebnis oder der Art der Ausnahme.
declare(strict_types=1);

require __DIR__ . '/../src/autoload.php';

[, $basis, $datei, $email, $remote, $token] = $argv;
$newsletter = $argv[6] ?? '';
$_SERVER['REMOTE_ADDR'] = $remote; // so sähe der Webserver den Leser
try {
    $c = new Newsletter\Client($basis, Newsletter\Schluessel::ausDatei($datei));
    $e = $c->anmelden($email, true, $token, quelle: 'website', newsletter: $newsletter);
    echo json_encode(['ok' => $e->ok, 'status' => $e->status, 'feld' => $e->feld, 'meldung' => $e->meldung]), "\n";
} catch (Newsletter\Exception\NewsletterException $x) {
    echo json_encode(['ausnahme' => (new ReflectionClass($x))->getShortName(), 'meldung' => $x->getMessage()]), "\n";
}
