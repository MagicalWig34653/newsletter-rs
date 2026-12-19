<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

/**
 * Answer for the reader. `ok` = accepted; `immediate` says what holds then: `false` = the confirmation mail is on its
 * way, `true` = confirmed at once because this form asks for no confirmation mail. Otherwise `message` holds a (German)
 * text the website can show the reader, and `field` the field concerned, if any (`email`, `consent`, `turnstile`).
 */
final class Result
{
    public function __construct(
        public readonly bool $ok,
        public readonly int $status,
        public readonly ?string $field = null,
        public readonly string $message = '',
        public readonly bool $immediate = false,
    ) {
    }
}
