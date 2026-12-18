<?php
// Treiber für den E2E-Test (tests/e2e.rs): spielt den Server der Website beim Vormerken.
// Aufruf: php e2e_vormerken.php BASIS-URL SCHLUESSEL-DATEI TAG E-MAIL REMOTE_ADDR TURNSTILE-TOKEN
// Ausgabe: JSON mit dem Ergebnis oder der Art der Ausnahme.
declare(strict_types=1);

require __DIR__ . '/../src/autoload.php';

[, $basis, $datei, $tag, $email, $remote, $token] = $argv;
$_SERVER['REMOTE_ADDR'] = $remote; // so sähe der Webserver den Leser
try {
    $c = new Newsletter\Client($basis, Newsletter\Schluessel::ausDatei($datei));
    $e = $c->vormerken($tag, $email, true, 'PLATZHALTER_VERSION', $token, einwilligungText: 'PLATZHALTER_EINWILLIGUNG', quelle: 'website');
    echo json_encode(['ok' => $e->ok, 'status' => $e->status, 'feld' => $e->feld, 'meldung' => $e->meldung, 'sofort' => $e->sofort]), "\n";
} catch (Newsletter\Exception\NewsletterException $x) {
    echo json_encode(['ausnahme' => (new ReflectionClass($x))->getShortName(), 'meldung' => $x->getMessage()]), "\n";
}
