<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

/**
 * Ermittelt die IP des Lesers, der das Formular abschickt.
 *
 * Standard ist `REMOTE_ADDR`. Eine Weiterleitungs-Kopfzeile zählt NUR, wenn `REMOTE_ADDR` in `$vertrauteProxys` liegt
 * (eigener Reverse-Proxy oder CDN). `X-Forwarded-For` wird von rechts gelesen; die erste Adresse, die kein vertrauter
 * Proxy ist, gilt (der linke Teil kommt vom Leser und ist fälschbar). Andere Kopfzeilen (`X-Real-IP`,
 * `CF-Connecting-IP`) gelten als einzelne Adresse. Alles Ungültige ergibt die Verbindungsadresse.
 */
final class LeserIp
{
    /** @param list<string> $vertrauteProxys CIDR-Bereiche oder Adressen der eigenen Proxys; leer = keiner Kopfzeile trauen */
    public static function ermitteln(array $server, array $vertrauteProxys = [], string $kopf = 'X-Forwarded-For'): ?string
    {
        $peer = self::normalisieren($server['REMOTE_ADDR'] ?? null);
        if ($peer === null || $vertrauteProxys === [] || !self::inEinem($peer, $vertrauteProxys)) {
            return $peer;
        }
        $roh = $server['HTTP_' . strtoupper(str_replace('-', '_', $kopf))] ?? null;
        if (!is_string($roh) || $roh === '') {
            return $peer;
        }
        if (strcasecmp($kopf, 'X-Forwarded-For') !== 0) {
            return self::normalisieren(trim($roh)) ?? $peer;
        }
        $stationen = array_map('trim', explode(',', $roh));
        if (count($stationen) > 20) {
            return $peer;
        }
        foreach (array_reverse($stationen) as $s) {
            $ip = self::normalisieren($s);
            if ($ip === null) {
                return $peer;
            }
            if (!self::inEinem($ip, $vertrauteProxys)) {
                return $ip;
            }
        }
        return $peer;
    }

    /** Kanonische Schreibweise (IPv4 auch aus IPv4-mapped IPv6); null, wenn keine Adresse. */
    public static function normalisieren(mixed $ip): ?string
    {
        if (!is_string($ip) || strlen($ip) > 45 || preg_match('/\A[0-9A-Fa-f:.]+\z/', $ip) !== 1) {
            return null;
        }
        $bin = @inet_pton($ip);
        if ($bin === false) {
            return null;
        }
        if (strlen($bin) === 16 && str_starts_with($bin, str_repeat("\0", 10) . "\xff\xff")) {
            $bin = substr($bin, 12);
        }
        $text = inet_ntop($bin);
        return $text === false ? null : $text;
    }

    /** @param list<string> $bereiche */
    private static function inEinem(string $ip, array $bereiche): bool
    {
        foreach ($bereiche as $b) {
            if (self::imBereich($ip, (string)$b)) {
                return true;
            }
        }
        return false;
    }

    private static function imBereich(string $ip, string $bereich): bool
    {
        $teile = explode('/', $bereich, 2);
        $netz = self::normalisieren(trim($teile[0]));
        if ($netz === null) {
            return false;
        }
        $a = inet_pton($ip);
        $b = inet_pton($netz);
        if ($a === false || $b === false || strlen($a) !== strlen($b)) {
            return false;
        }
        $max = strlen($a) * 8;
        $bits = isset($teile[1]) ? (ctype_digit(trim($teile[1])) ? (int)trim($teile[1]) : -1) : $max;
        if ($bits < 0 || $bits > $max) {
            return false;
        }
        $voll = intdiv($bits, 8);
        $rest = $bits % 8;
        if ($voll > 0 && substr($a, 0, $voll) !== substr($b, 0, $voll)) {
            return false;
        }
        if ($rest === 0) {
            return true;
        }
        $maske = (0xFF << (8 - $rest)) & 0xFF;
        return (ord($a[$voll]) & $maske) === (ord($b[$voll]) & $maske);
    }
}
