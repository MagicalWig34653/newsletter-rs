<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

use Newsletter\Exception\TransportException;

/** cURL mit Zertifikatsprüfung, ohne Weiterleitungen, nur http/https, begrenzte Zeit und Antwortgröße. */
final class CurlTransport implements Transport
{
    public function __construct(private readonly int $maxAntwortBytes = 65_536)
    {
    }

    public function senden(string $url, array $kopf, string $body, int $timeoutMs): array
    {
        $h = curl_init($url);
        if ($h === false) {
            throw new TransportException('HTTP-Client nicht verfügbar');
        }
        $empfangen = '';
        curl_setopt_array($h, [
            CURLOPT_POST => true,
            CURLOPT_POSTFIELDS => $body,
            CURLOPT_HTTPHEADER => $kopf,
            CURLOPT_FOLLOWLOCATION => false,
            CURLOPT_PROTOCOLS => CURLPROTO_HTTP | CURLPROTO_HTTPS,
            CURLOPT_SSL_VERIFYPEER => true,
            CURLOPT_SSL_VERIFYHOST => 2,
            CURLOPT_CONNECTTIMEOUT_MS => min(5000, $timeoutMs),
            CURLOPT_TIMEOUT_MS => $timeoutMs,
            CURLOPT_NOSIGNAL => true,
            CURLOPT_WRITEFUNCTION => function ($c, string $teil) use (&$empfangen): int {
                $empfangen .= $teil;
                return strlen($empfangen) > $this->maxAntwortBytes ? 0 : strlen($teil);
            },
        ]);
        $ok = curl_exec($h);
        $status = (int)curl_getinfo($h, CURLINFO_RESPONSE_CODE);
        $nr = curl_errno($h);
        unset($h);
        if ($ok === false || $nr !== 0 || $status === 0) {
            // curl_error() kann die Adresse enthalten; nur die Nummer melden.
            throw new TransportException('Anfrage fehlgeschlagen (curl-Fehler ' . $nr . ')');
        }
        return ['status' => $status, 'body' => $empfangen];
    }
}
