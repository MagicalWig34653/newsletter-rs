<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

use Newsletter\Exception\KonfigurationException;
use Newsletter\Exception\TransportException;

/**
 * Page on the customer's website for the links in newsletter mails (way A, card 9BE7E000): confirm, unsubscribe and
 * the tag confirmation run over the website's own address. The page shows title, text and a button; the website puts
 * them into its own layout (see `examples/newsletter.php`).
 *
 * Opening a link only checks it (mail scanners open links in advance); the button carries it out. The one-click
 * unsubscribe of mail programs (POST with `List-Unsubscribe=One-Click`) is carried out directly.
 */
final class LinkPage
{
    private const ACTIONS = [
        'bestaetigen' => ['Anmeldung bestätigen', 'Bitte bestätigen Sie Ihre Anmeldung zum Newsletter.', 'Anmeldung bestätigen'],
        'abmelden' => ['Newsletter abbestellen', 'Möchten Sie den Newsletter abbestellen?', 'Abbestellen'],
        'vormerken-bestaetigen' => ['Eintrag bestätigen', 'Bitte bestätigen Sie Ihren Eintrag.', 'Eintrag bestätigen'],
        'vormerken-austragen' => ['Eintrag löschen', 'Möchten Sie Ihren Eintrag löschen?', 'Eintrag löschen'],
    ];
    private const DONE = [
        'bestaetigt' => ['Vielen Dank', 'Ihre Anmeldung ist bestätigt.'],
        'abgemeldet' => ['Sie sind abgemeldet', 'Sie erhalten ab jetzt keinen Newsletter mehr von uns.'],
        'ausgetragen' => ['Eintrag gelöscht', 'Ihr Eintrag ist gelöscht.'],
    ];

    private readonly string $url;
    private readonly Transport $transport;
    /** @var \Closure(): int */
    private readonly \Closure $clock;

    /**
     * @param string $systemUrl address of the newsletter system (https; http only for localhost)
     * @param list<string> $trustedProxies own proxies in front of the website server (see {@see LeserIp})
     */
    public function __construct(
        string $systemUrl,
        private readonly Schluessel $key,
        ?Transport $transport = null,
        ?callable $clock = null,
        private readonly array $trustedProxies = [],
        private readonly string $proxyHeader = 'X-Forwarded-For',
    ) {
        $base = rtrim($systemUrl, '/');
        $parts = parse_url($base);
        $scheme = strtolower((string)($parts['scheme'] ?? ''));
        $host = strtolower((string)($parts['host'] ?? ''));
        $local = in_array($host, ['localhost', '127.0.0.1', '[::1]', '::1'], true);
        if ($host === '' || !($scheme === 'https' || ($scheme === 'http' && $local))) {
            throw new KonfigurationException('Adresse des Newsletter-Systems braucht https (http nur für localhost)');
        }
        $this->url = $base . '/api/website/link';
        $this->transport = $transport ?? new CurlTransport();
        $this->clock = $clock === null ? static fn(): int => time() : \Closure::fromCallable($clock);
    }

    /**
     * Handles the current request.
     *
     * @param array<string, mixed> $get `$_GET`
     * @param array<string, mixed> $post `$_POST`
     * @param array<string, mixed> $server `$_SERVER`
     * @return array{status: int, state: string, title: string, text: string, button: ?string, action: string,
     *     token: string, raw: ?string}
     *   `state`: `ask` (show the button as a POST form with `aktion` and `token`), `done`, `invalid`, `expired`,
     *   `error` or `check` (answer `raw` as plain text: check of the address by the newsletter system).
     */
    public function handle(array $get, array $post, array $server): array
    {
        $action = is_string($get['aktion'] ?? null) ? $get['aktion'] : (is_string($post['aktion'] ?? null) ? $post['aktion'] : '');
        $token = is_string($post['token'] ?? null) ? $post['token'] : (is_string($get['token'] ?? null) ? $get['token'] : '');
        if ($action === 'pruefen') {
            $challenge = is_string($get['c'] ?? null) ? $get['c'] : '';
            return $this->result(200, 'check', '', '', null, $action, '', hash_hmac('sha256', "link-check\n" . $challenge, $this->key->wert()));
        }
        if (!isset(self::ACTIONS[$action]) || $token === '') {
            return $this->result(404, 'invalid', 'Dieser Link ist nicht gültig', 'Bitte prüfen Sie, ob der Link vollständig ist.', null, $action, $token);
        }
        $run = strtoupper((string)($server['REQUEST_METHOD'] ?? 'GET')) === 'POST';
        $ip = LeserIp::ermitteln($server, $this->trustedProxies, $this->proxyHeader) ?? '';
        try {
            [$status, $data] = $this->call(['aktion' => $action, 'token' => $token, 'leser_ip' => $ip, 'ausfuehren' => $run]);
        } catch (TransportException) {
            return $this->result(503, 'error', 'Das hat leider nicht geklappt', 'Bitte versuchen Sie es später noch einmal.', null, $action, $token);
        }
        $outcome = is_string($data['ergebnis'] ?? null) ? $data['ergebnis'] : '';
        [$title, $text, $button] = self::ACTIONS[$action];
        if ($status === 200 && $outcome === 'gueltig') {
            return $this->result(200, 'ask', $title, $text, $button, $action, $token);
        }
        if ($status === 200 && isset(self::DONE[$outcome])) {
            return $this->result(200, 'done', self::DONE[$outcome][0], self::DONE[$outcome][1], null, $action, $token);
        }
        if ($status === 410) {
            return $this->result(410, 'expired', 'Dieser Link ist abgelaufen', 'Bitte melden Sie sich noch einmal an.', null, $action, $token);
        }
        if ($status === 404) {
            return $this->result(404, 'invalid', 'Dieser Link ist nicht mehr gültig', 'Wir können diesen Link leider nicht zuordnen.', null, $action, $token);
        }
        return $this->result(503, 'error', 'Das hat leider nicht geklappt', 'Bitte versuchen Sie es später noch einmal.', null, $action, $token);
    }

    /** @return array{0: int, 1: array<string, mixed>} */
    private function call(array $data): array
    {
        $body = json_encode($data, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
        $time = ($this->clock)();
        $answer = $this->transport->senden($this->url, [
            'Content-Type: application/json',
            'Accept: application/json',
            'X-Newsletter-Zeit: ' . $time,
            'X-Newsletter-Signatur: ' . Signatur::berechne($this->key->wert(), $time, $body),
        ], $body, 15_000);
        $decoded = json_decode((string)$answer['body'], true);
        return [(int)$answer['status'], is_array($decoded) ? $decoded : []];
    }

    /** @return array{status: int, state: string, title: string, text: string, button: ?string, action: string, token: string, raw: ?string} */
    private function result(int $status, string $state, string $title, string $text, ?string $button, string $action, string $token, ?string $raw = null): array
    {
        return compact('status', 'state', 'title', 'text', 'button', 'action', 'token', 'raw');
    }
}
