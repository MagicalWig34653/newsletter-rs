<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

/** Schickt eine POST-Anfrage; austauschbar für Tests. */
interface Transport
{
    /**
     * @param list<string> $kopf Kopfzeilen wie `Content-Type: application/json`
     * @return array{status:int, body:string}
     * @throws Exception\TransportException wenn keine Antwort kommt
     */
    public function senden(string $url, array $kopf, string $body, int $timeoutMs): array;
}
