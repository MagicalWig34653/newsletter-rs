<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

/**
 * Determines the IP of the reader who submits the form.
 *
 * Default is `REMOTE_ADDR`. A forwarding header counts ONLY if `REMOTE_ADDR` is in `$trustedProxies` (own reverse proxy
 * or CDN). `X-Forwarded-For` is read from the right; the first address that is not a trusted proxy counts (the left part
 * comes from the reader and can be forged). Other headers (`X-Real-IP`, `CF-Connecting-IP`) are a single address.
 * Anything invalid gives the connection address.
 */
final class ReaderIp
{
    /** @param list<string> $trustedProxies CIDR ranges or addresses of the own proxies; empty = trust no header */
    public static function detect(array $server, array $trustedProxies = [], string $header = 'X-Forwarded-For'): ?string
    {
        $peer = self::normalize($server['REMOTE_ADDR'] ?? null);
        if ($peer === null || $trustedProxies === [] || !self::inAny($peer, $trustedProxies)) {
            return $peer;
        }
        $raw = $server['HTTP_' . strtoupper(str_replace('-', '_', $header))] ?? null;
        if (!is_string($raw) || $raw === '') {
            return $peer;
        }
        if (strcasecmp($header, 'X-Forwarded-For') !== 0) {
            return self::normalize(trim($raw)) ?? $peer;
        }
        $hops = array_map('trim', explode(',', $raw));
        if (count($hops) > 20) {
            return $peer;
        }
        foreach (array_reverse($hops) as $s) {
            $ip = self::normalize($s);
            if ($ip === null) {
                return $peer;
            }
            if (!self::inAny($ip, $trustedProxies)) {
                return $ip;
            }
        }
        return $peer;
    }

    /** Canonical form (IPv4 also from IPv4-mapped IPv6); null if it is no address. */
    public static function normalize(mixed $ip): ?string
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

    /** @param list<string> $ranges */
    private static function inAny(string $ip, array $ranges): bool
    {
        foreach ($ranges as $b) {
            if (self::inRange($ip, (string)$b)) {
                return true;
            }
        }
        return false;
    }

    private static function inRange(string $ip, string $range): bool
    {
        $parts = explode('/', $range, 2);
        $net = self::normalize(trim($parts[0]));
        if ($net === null) {
            return false;
        }
        $a = inet_pton($ip);
        $b = inet_pton($net);
        if ($a === false || $b === false || strlen($a) !== strlen($b)) {
            return false;
        }
        $max = strlen($a) * 8;
        $bits = isset($parts[1]) ? (ctype_digit(trim($parts[1])) ? (int)trim($parts[1]) : -1) : $max;
        if ($bits < 0 || $bits > $max) {
            return false;
        }
        $full = intdiv($bits, 8);
        $rest = $bits % 8;
        if ($full > 0 && substr($a, 0, $full) !== substr($b, 0, $full)) {
            return false;
        }
        if ($rest === 0) {
            return true;
        }
        $mask = (0xFF << (8 - $rest)) & 0xFF;
        return (ord($a[$full]) & $mask) === (ord($b[$full]) & $mask);
    }
}
