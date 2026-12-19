<?php
// Driver for the E2E test (tests/e2e.rs): plays the server of the website during a preregistration.
// Usage: php e2e_preregister.php BASE-URL KEY-FILE TAG EMAIL REMOTE_ADDR TURNSTILE-TOKEN
// Output: JSON with the result or the kind of exception.
declare(strict_types=1);

require __DIR__ . '/../src/autoload.php';

[, $base, $file, $tag, $email, $remote, $token] = $argv;
$_SERVER['REMOTE_ADDR'] = $remote; // as the web server would see the reader
try {
    $c = new Newsletter\Client($base, Newsletter\Key::fromFile($file));
    $r = $c->preregister($tag, $email, true, 'PLATZHALTER_VERSION', $token, consentText: 'PLATZHALTER_EINWILLIGUNG', source: 'website');
    echo json_encode(['ok' => $r->ok, 'status' => $r->status, 'field' => $r->field, 'message' => $r->message, 'immediate' => $r->immediate]), "\n";
} catch (Newsletter\Exception\NewsletterException $x) {
    echo json_encode(['exception' => (new ReflectionClass($x))->getShortName(), 'message' => $x->getMessage()]), "\n";
}
