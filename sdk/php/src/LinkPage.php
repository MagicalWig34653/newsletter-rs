<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

use Newsletter\Exception\ConfigurationException;
use Newsletter\Exception\TransportException;

/**
 * Page on the customer's website for the links in newsletter mails (way A, card 9BE7E000): confirm, unsubscribe and
 * the tag confirmation run over the website's own address. The page shows title, text and a button; the website puts
 * them into its own layout (see `examples/newsletter.php`).
 *
 * Opening a link only checks it (mail scanners open links in advance); the button carries it out. On confirm pages
 * the result also has `check`: the bot protection of the newsletter system, after which the page sends the
 * confirmation by itself (see `examples/newsletter.php`; without it the button does everything). The one-click
 * unsubscribe of mail programs (POST with `List-Unsubscribe=One-Click`) is carried out directly.
 */
final class LinkPage
{
    private const ACTIONS = [
        'confirm' => ['Anmeldung bestätigen', 'Bitte bestätigen Sie Ihre Anmeldung zum Newsletter.', 'Anmeldung bestätigen'],
        'unsubscribe' => ['Newsletter abmelden', 'Möchten Sie sich vom Newsletter abmelden?', 'Abmelden'],
        'preregister-confirm' => ['Eintrag bestätigen', 'Bitte bestätigen Sie Ihren Eintrag.', 'Eintrag bestätigen'],
        'preregister-remove' => ['Eintrag löschen', 'Möchten Sie Ihren Eintrag löschen?', 'Eintrag löschen'],
    ];
    private const DONE = [
        'confirmed' => ['Vielen Dank', 'Ihre Anmeldung ist bestätigt.'],
        'already' => ['Sie sind schon angemeldet', 'Ihre Anmeldung ist bereits bestätigt.'],
        'unsubscribed' => ['Sie sind abgemeldet', 'Sie erhalten ab jetzt keinen Newsletter mehr von uns.'],
        'removed' => ['Eintrag gelöscht', 'Ihr Eintrag ist gelöscht.'],
    ];

    private readonly string $url;
    private readonly string $photoUrl;
    private readonly Transport $transport;
    /** @var \Closure(): int */
    private readonly \Closure $clock;

    /**
     * @param string $systemUrl address of the newsletter system (https; http only for localhost)
     * @param list<string> $trustedProxies own proxies in front of the website server (see {@see ReaderIp})
     */
    public function __construct(
        string $systemUrl,
        private readonly Key $key,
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
            throw new ConfigurationException('the address of the newsletter system needs https (http only for localhost)');
        }
        $this->url = $base . '/api/website/link';
        $this->photoUrl = $base . '/api/website/photo';
        // Images and documents are larger than the usual answers.
        $this->transport = $transport ?? new CurlTransport(16_000_000);
        $this->clock = $clock === null ? static fn(): int => time() : \Closure::fromCallable($clock);
    }

    /**
     * Handles the current request.
     *
     * @param array<string, mixed> $get `$_GET`
     * @param array<string, mixed> $post `$_POST`
     * @param array<string, mixed> $server `$_SERVER`
     * @return array{status: int, state: string, title: string, text: string, button: ?string, action: string,
     *     token: string, raw: ?string, type: ?string}
     *   `state`: `ask` (show the button as a POST form with `action` and `token`), `done`, `invalid`, `expired`,
     *   `error`, `photo` or `media` (answer `raw` with the content type `type`: an image or document of a newsletter)
     *   or `check` (answer `raw` as plain text: check of the address by the newsletter system).
     */
    public function handle(array $get, array $post, array $server): array
    {
        $action = is_string($get['action'] ?? null) ? $get['action'] : (is_string($post['action'] ?? null) ? $post['action'] : '');
        $token = is_string($post['token'] ?? null) ? $post['token'] : (is_string($get['token'] ?? null) ? $get['token'] : '');
        if ($action === 'check') {
            $challenge = is_string($get['c'] ?? null) ? $get['c'] : '';
            return $this->result(200, 'check', '', '', null, $action, '', hash_hmac('sha256', "link-check\n" . $challenge, $this->key->value()));
        }
        if ($action === 'photo' || $action === 'media') {
            return $this->medium($action, is_string($get['id'] ?? null) ? $get['id'] : '');
        }
        if (!isset(self::ACTIONS[$action]) || $token === '') {
            return $this->result(404, 'invalid', 'Dieser Link ist nicht gültig', 'Bitte prüfen Sie, ob der Link vollständig ist.', null, $action, $token);
        }
        $run = strtoupper((string)($server['REQUEST_METHOD'] ?? 'GET')) === 'POST';
        $ip = ReaderIp::detect($server, $this->trustedProxies, $this->proxyHeader) ?? '';
        try {
            $request = ['action' => $action, 'token' => $token, 'reader_ip' => $ip, 'run' => $run];
            // The answer of the bot protection: the page sent the confirmation by itself.
            if ($run && is_string($post['protection'] ?? null) && $post['protection'] !== '') {
                $request['protection'] = $post['protection'];
            }
            [$status, $data] = $this->call($request);
        } catch (TransportException) {
            return $this->result(503, 'error', 'Das hat leider nicht geklappt', 'Bitte versuchen Sie es später noch einmal.', null, $action, $token);
        }
        $outcome = is_string($data['result'] ?? null) ? $data['result'] : '';
        [$title, $text, $button] = self::ACTIONS[$action];
        if ($status === 200 && $outcome === 'valid') {
            $page = $this->result(200, 'ask', $title, $text, $button, $action, $token);
            if (is_array($data['check'] ?? null)) {
                $page['check'] = $data['check'];
            }
            return $page;
        }
        // The check refused the automatic confirmation: the button stays.
        if ($status === 422 && isset($request['protection'])) {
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

    /**
     * Image or document of a newsletter: the mail points to this page, the page fetches the file from the newsletter
     * system and hands it on (`raw` with the content type `type`), so mails never show the system's address.
     * `photo` is the name from before the media library; both do the same.
     */
    private function medium(string $action, string $id): array
    {
        if (preg_match('/^[A-Za-z0-9_-]{43}$/', $id) !== 1) {
            return $this->result(404, 'invalid', '', '', null, $action, '');
        }
        try {
            $answer = $this->post($this->photoUrl, ['token' => $id]);
        } catch (TransportException) {
            return $this->result(503, 'error', '', '', null, $action, '');
        }
        if ((int)$answer['status'] !== 200) {
            return $this->result((int)$answer['status'] === 404 ? 404 : 503, 'invalid', '', '', null, $action, '');
        }
        $raw = (string)$answer['body'];
        // The system only hands out these formats; their first bytes say which one it is.
        $type = match (true) {
            str_starts_with($raw, "\x89PNG") => 'image/png',
            str_starts_with($raw, 'GIF8') => 'image/gif',
            str_starts_with($raw, '%PDF') => 'application/pdf',
            default => 'image/jpeg',
        };
        return $this->result(200, $action, '', '', null, $action, '', $raw, $type);
    }

    /** @return array{0: int, 1: array<string, mixed>} */
    private function call(array $data): array
    {
        $answer = $this->post($this->url, $data);
        $decoded = json_decode((string)$answer['body'], true);
        return [(int)$answer['status'], is_array($decoded) ? $decoded : []];
    }

    /** @return array{status: int, body: string} */
    private function post(string $url, array $data): array
    {
        $body = json_encode($data, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
        $time = ($this->clock)();
        return $this->transport->send($url, [
            'Content-Type: application/json',
            'Accept: application/json',
            'X-Newsletter-Time: ' . $time,
            'X-Newsletter-Signature: ' . Signature::compute($this->key->value(), $time, $body),
        ], $body, 15_000);
    }

    /** @return array{status: int, state: string, title: string, text: string, button: ?string, action: string, token: string, raw: ?string, type: ?string} */
    private function result(int $status, string $state, string $title, string $text, ?string $button, string $action, string $token, ?string $raw = null, ?string $type = null): array
    {
        return compact('status', 'state', 'title', 'text', 'button', 'action', 'token', 'raw', 'type');
    }
}
