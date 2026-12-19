<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

use Newsletter\Exception\ConfigurationException;

/** Key shared with the newsletter system (`NEWSLETTER_WEBSITE_KEY` there). */
final class Key
{
    public const MIN_LENGTH = 32;

    private function __construct(private readonly string $value)
    {
    }

    public static function fromText(string $value): self
    {
        $value = trim($value);
        if (mb_strlen($value) < self::MIN_LENGTH) {
            throw new ConfigurationException('key too short (at least ' . self::MIN_LENGTH . ' characters)');
        }
        return new self($value);
    }

    /** Reads the key from a file outside the web folder; readable by its owner only (chmod 600). */
    public static function fromFile(string $path): self
    {
        clearstatcache(true, $path);
        $permissions = @fileperms($path);
        if ($permissions === false) {
            throw new ConfigurationException('key file not readable');
        }
        if (($permissions & 0o077) !== 0) {
            throw new ConfigurationException('key file is readable for others; please chmod 600');
        }
        $content = @file_get_contents($path);
        if ($content === false) {
            throw new ConfigurationException('key file not readable');
        }
        return self::fromText($content);
    }

    /** @internal */
    public function value(): string
    {
        return $this->value;
    }

    public function __debugInfo(): array
    {
        return ['value' => '***'];
    }
}
