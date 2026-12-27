<?php
// SPDX-License-Identifier: MIT
// Page for the links in newsletter mails on your own website (way A). Upload next to your pages, enter the address
// below in the administration under "Adresse in E-Mails" and press "Prüfen und speichern".
// Put the key file (newsletter-key.txt) OUTSIDE the web folder and enter its path here.
declare(strict_types=1);

require __DIR__ . '/newsletter-sdk/src/autoload.php';

$systemUrl = getenv('NEWSLETTER_SYSTEM_URL') ?: 'https://newsletter.example.test';
$keyFile = getenv('NEWSLETTER_KEY_FILE') ?: __DIR__ . '/../newsletter-key.txt';

$page = (new Newsletter\LinkPage($systemUrl, Newsletter\Key::fromFile($keyFile)))
    ->handle($_GET, $_POST, $_SERVER);

if ($page['action'] === 'photo' || $page['action'] === 'media') {
    // Images and documents of newsletters are public by design (they are in the mails). A replaced file reaches
    // every reader by the next day.
    http_response_code($page['status']);
    if ($page['raw'] !== null) {
        header('Content-Type: ' . $page['type']);
        if ($page['type'] === 'application/pdf') {
            // Without it a browser would save the document under the name of this script.
            header('Content-Disposition: inline; filename="document.pdf"');
        }
        header('X-Content-Type-Options: nosniff');
        header('Cache-Control: public, max-age=86400');
        echo $page['raw'];
    }
    return;
}
// The token is part of the address: no referrer, no caching, no visitor statistics on this page.
header('Referrer-Policy: no-referrer');
header('Cache-Control: no-store');
http_response_code($page['status']);
if ($page['state'] === 'check') {
    header('Content-Type: text/plain; charset=utf-8');
    echo $page['raw'];
    return;
}
$e = static fn(string $s): string => htmlspecialchars($s, ENT_QUOTES, 'UTF-8');
?>
<!doctype html>
<html lang="de">
<head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="robots" content="noindex">
<title><?= $e($page['title']) ?></title></head>
<body>
<main>
  <h1><?= $e($page['title']) ?></h1>
  <p><?= $e($page['text']) ?></p>
  <?php if ($page['button'] !== null): ?>
  <form method="post">
    <input type="hidden" name="action" value="<?= $e($page['action']) ?>">
    <input type="hidden" name="token" value="<?= $e($page['token']) ?>">
    <button type="submit"><?= $e($page['button']) ?></button>
  </form>
  <?php endif; ?>
</main>
</body>
</html>
