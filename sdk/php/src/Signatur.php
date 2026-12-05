<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

/** HMAC-SHA256 über `"v1\n{zeit}\n{body}"`, wie das Newsletter-System sie prüft (±5 Minuten). */
final class Signatur
{
    public static function berechne(string $schluessel, int $zeit, string $body): string
    {
        return 'v1=' . hash_hmac('sha256', "v1\n" . $zeit . "\n" . $body, $schluessel);
    }
}
