<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

/**
 * Antwort für den Leser. `ok` = angenommen; `sofort` sagt, was dann gilt: `false` = die Bestätigungs-Mail ist unterwegs,
 * `true` = sofort bestätigt, weil dieses Formular keine Bestätigungs-Mail verlangt. Sonst steht in `meldung` ein Text,
 * den die Website dem Leser zeigen kann, und in `feld` gegebenenfalls das betroffene Feld (`email`, `einwilligung`,
 * `turnstile`).
 */
final class Ergebnis
{
    public function __construct(
        public readonly bool $ok,
        public readonly int $status,
        public readonly ?string $feld = null,
        public readonly string $meldung = '',
        public readonly bool $sofort = false,
    ) {
    }
}
