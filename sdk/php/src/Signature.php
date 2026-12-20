<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

/** HMAC-SHA256 over `"v1\n{time}\n{body}"`, as the newsletter system verifies it (±5 minutes). */
final class Signature
{
    public static function compute(string $key, int $time, string $body): string
    {
        return 'v1=' . hash_hmac('sha256', "v1\n" . $time . "\n" . $body, $key);
    }
}
