<?php
// SPDX-License-Identifier: MIT
// Loader without Composer: require __DIR__ . '/sdk/php/src/autoload.php';
declare(strict_types=1);

spl_autoload_register(static function (string $class): void {
    if (!str_starts_with($class, 'Newsletter\\')) {
        return;
    }
    $file = __DIR__ . '/' . str_replace('\\', '/', substr($class, strlen('Newsletter\\'))) . '.php';
    if (is_file($file)) {
        require $file;
    }
});
