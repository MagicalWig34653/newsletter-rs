<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

/** Sends a POST request; replaceable in tests. */
interface Transport
{
    /**
     * @param list<string> $headers header lines like `Content-Type: application/json`
     * @return array{status:int, body:string}
     * @throws Exception\TransportException if no answer arrives
     */
    public function send(string $url, array $headers, string $body, int $timeoutMs): array;
}
