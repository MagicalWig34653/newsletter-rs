<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

use Newsletter\Exception\TransportException;

/** cURL with certificate checks, no redirects, http/https only, limited time and response size. */
final class CurlTransport implements Transport
{
    public function __construct(private readonly int $maxResponseBytes = 65_536)
    {
    }

    public function send(string $url, array $headers, string $body, int $timeoutMs): array
    {
        $h = curl_init($url);
        if ($h === false) {
            throw new TransportException('HTTP client not available');
        }
        $received = '';
        curl_setopt_array($h, [
            CURLOPT_POST => true,
            CURLOPT_POSTFIELDS => $body,
            CURLOPT_HTTPHEADER => $headers,
            CURLOPT_FOLLOWLOCATION => false,
            CURLOPT_PROTOCOLS => CURLPROTO_HTTP | CURLPROTO_HTTPS,
            CURLOPT_SSL_VERIFYPEER => true,
            CURLOPT_SSL_VERIFYHOST => 2,
            CURLOPT_CONNECTTIMEOUT_MS => min(5000, $timeoutMs),
            CURLOPT_TIMEOUT_MS => $timeoutMs,
            CURLOPT_NOSIGNAL => true,
            CURLOPT_WRITEFUNCTION => function ($c, string $chunk) use (&$received): int {
                $received .= $chunk;
                return strlen($received) > $this->maxResponseBytes ? 0 : strlen($chunk);
            },
        ]);
        $ok = curl_exec($h);
        $status = (int)curl_getinfo($h, CURLINFO_RESPONSE_CODE);
        $errno = curl_errno($h);
        unset($h);
        if ($ok === false || $errno !== 0 || $status === 0) {
            // curl_error() may contain the address; report the number only.
            throw new TransportException('request failed (curl error ' . $errno . ')');
        }
        return ['status' => $status, 'body' => $received];
    }
}
