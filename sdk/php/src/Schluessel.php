<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

use Newsletter\Exception\KonfigurationException;

/** Gemeinsamer Schlüssel mit dem Newsletter-System (dort `NEWSLETTER_WEBSITE_KEY`). */
final class Schluessel
{
    public const MIN_LAENGE = 32;

    private function __construct(private readonly string $wert)
    {
    }

    public static function ausText(string $wert): self
    {
        $wert = trim($wert);
        if (mb_strlen($wert) < self::MIN_LAENGE) {
            throw new KonfigurationException('Schlüssel zu kurz (mindestens ' . self::MIN_LAENGE . ' Zeichen)');
        }
        return new self($wert);
    }

    /** Liest den Schlüssel aus einer Datei außerhalb des Web-Verzeichnisses; nur für den Besitzer lesbar (chmod 600). */
    public static function ausDatei(string $pfad): self
    {
        clearstatcache(true, $pfad);
        $rechte = @fileperms($pfad);
        if ($rechte === false) {
            throw new KonfigurationException('Schlüsseldatei nicht lesbar');
        }
        if (($rechte & 0o077) !== 0) {
            throw new KonfigurationException('Schlüsseldatei ist für andere lesbar; bitte chmod 600');
        }
        $inhalt = @file_get_contents($pfad);
        if ($inhalt === false) {
            throw new KonfigurationException('Schlüsseldatei nicht lesbar');
        }
        return self::ausText($inhalt);
    }

    /** @internal */
    public function wert(): string
    {
        return $this->wert;
    }

    public function __debugInfo(): array
    {
        return ['wert' => '***'];
    }
}
