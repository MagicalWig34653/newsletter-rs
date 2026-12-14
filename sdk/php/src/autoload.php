<?php
// SPDX-License-Identifier: MIT
// Lader ohne Composer: require __DIR__ . '/sdk/php/src/autoload.php';
declare(strict_types=1);

spl_autoload_register(static function (string $klasse): void {
    if (!str_starts_with($klasse, 'Newsletter\\')) {
        return;
    }
    $datei = __DIR__ . '/' . str_replace('\\', '/', substr($klasse, strlen('Newsletter\\'))) . '.php';
    if (is_file($datei)) {
        require $datei;
    }
});
