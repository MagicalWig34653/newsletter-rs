<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

use Newsletter\Exception\RejectedException;
use Newsletter\Exception\ConfigurationException;
use Newsletter\Exception\TransportException;

/**
 * Passes newsletter sign-ups and preregistrations from the website's server on to the newsletter system.
 *
 * The reader only talks to the website; the address of the newsletter system stays hidden. Every request is signed with
 * the shared key and carries the reader's IP and Turnstile answer. The newsletter system verifies Turnstile itself,
 * with the reader's IP, and stores that IP as proof of the sign-up.
 */
final class Client
{
    private const PATH = '/api/website/';

    private readonly string $url;
    private readonly Transport $transport;
    /** @var \Closure(): int */
    private readonly \Closure $clock;

    /**
     * @param string $baseUrl address of the newsletter system, e.g. `https://news.example.org` (https; http only for localhost)
     * @param list<string> $trustedProxies own proxies in front of the website server (see {@see ReaderIp})
     * @param string $proxyHeader header of these proxies holding the reader's IP
     * @param callable(): int|null $clock Unix time (for tests)
     */
    public function __construct(
        string $baseUrl,
        private readonly Key $key,
        ?Transport $transport = null,
        ?callable $clock = null,
        private readonly array $trustedProxies = [],
        private readonly string $proxyHeader = 'X-Forwarded-For',
        private readonly int $timeoutMs = 15_000,
    ) {
        $base = rtrim($baseUrl, '/');
        $parts = parse_url($base);
        $scheme = strtolower((string)($parts['scheme'] ?? ''));
        $host = strtolower((string)($parts['host'] ?? ''));
        $local = in_array($host, ['localhost', '127.0.0.1', '[::1]', '::1'], true);
        if ($host === '' || !($scheme === 'https' || ($scheme === 'http' && $local))) {
            throw new ConfigurationException('the address of the newsletter system needs https (http only for localhost)');
        }
        if (isset($parts['user']) || isset($parts['query']) || isset($parts['fragment'])) {
            throw new ConfigurationException('the address of the newsletter system must not carry credentials, a query or a fragment');
        }
        $this->url = $base . self::PATH;
        $this->transport = $transport ?? new CurlTransport();
        $this->clock = $clock === null ? static fn(): int => time() : \Closure::fromCallable($clock);
    }

    /**
     * Signs a reader up. With `ok` the confirmation mail is on its way (double opt-in), or with `immediate` the sign-up
     * already counts (form without confirmation mail).
     *
     * @param string $turnstile answer of the Turnstile widget (`cf-turnstile-response`)
     * @param string $source origin, e.g. `website-footer` (default `website`)
     * @param string $honeypot content of a hidden field; filled means a bot, nothing happens
     * @param string|null $readerIp IP of the reader; null = from `$_SERVER` via {@see ReaderIp}
     * @param string $newsletter key of the newsletter; empty = the default newsletter
     * @param string $form id of the form whose Secret Key checks Turnstile; empty = the earlier customer-wide key
     * @throws ConfigurationException|RejectedException|TransportException
     */
    public function subscribe(
        string $email,
        bool $consent,
        string $turnstile,
        string $source = '',
        string $honeypot = '',
        ?string $readerIp = null,
        string $newsletter = '',
        string $form = '',
    ): Result {
        return $this->send('subscribe', [
            'email' => $email,
            'consent' => $consent,
            'website' => $honeypot,
            'source' => $source,
        ] + ($newsletter === '' ? [] : ['newsletter' => $newsletter])
          + ($form === '' ? [] : ['form' => $form]), $turnstile, $readerIp);
    }

    /**
     * Preregisters a reader for an offer (interest list) without subscribing to the newsletter. Only the click in the
     * confirmation mail sets the tag, unless the tag needs none (`immediate`). `ok` means accepted, not that a mail was
     * sent in every case (see README).
     *
     * The website owns the form texts: it passes which version the reader agreed to; the newsletter system records it.
     *
     * @param string $tag id of the tag (from the newsletter system's administration)
     * @param string $consentVersion version of the consent shown (1 to 64 characters)
     * @param string $turnstile answer of the Turnstile widget (`cf-turnstile-response`)
     * @param string $consentText wording shown (up to 1000 characters)
     * @param string $source origin, e.g. `website-offer` (default `website`)
     * @param string $honeypot content of a hidden field; filled means a bot, nothing happens
     * @param string|null $readerIp IP of the reader; null = from `$_SERVER` via {@see ReaderIp}
     * @param string $form id of the form whose Secret Key checks Turnstile; empty = the earlier customer-wide key
     * @throws ConfigurationException|RejectedException|TransportException
     */
    public function preregister(
        string $tag,
        string $email,
        bool $consent,
        string $consentVersion,
        string $turnstile,
        string $consentText = '',
        string $source = '',
        string $honeypot = '',
        ?string $readerIp = null,
        string $form = '',
    ): Result {
        return $this->send('preregister', [
            'tag' => $tag,
            'email' => $email,
            'consent' => $consent,
            'consent_version' => $consentVersion,
            'consent_text' => $consentText,
            'website' => $honeypot,
            'source' => $source,
        ] + ($form === '' ? [] : ['form' => $form]), $turnstile, $readerIp);
    }

    public static function forWebsite(string $baseUrl, string $websiteKey): self
    {
        return new self($baseUrl, Key::fromText($websiteKey));
    }

    /**
     * @param string $turnstile answer of the form's check (Turnstile or the signup protection); empty without one
     * @return array{ok: bool, immediate: bool, message: string}
     */
    public function submitForm(
        string $formId,
        string $email,
        bool $consent,
        string $consentText,
        string $turnstile = '',
        string $honeypot = '',
        ?string $readerIp = null,
    ): array {
        $result = $this->send('forms', [
            'form_id' => $formId,
            'email' => $email,
            'consent' => $consent,
            'consent_text' => $consentText,
            'website' => $honeypot,
        ], $turnstile, $readerIp);
        return ['ok' => $result->ok, 'immediate' => $result->immediate, 'message' => $result->message];
    }

    /** @param array<string, string|bool> $data */
    private function send(string $way, array $data, string $turnstile, ?string $readerIp): Result
    {
        $ip = $readerIp === null
            ? ReaderIp::detect($_SERVER, $this->trustedProxies, $this->proxyHeader)
            : ReaderIp::normalize(trim($readerIp));
        if ($ip === null) {
            throw new ConfigurationException('the reader IP is missing or invalid');
        }
        $body = json_encode(
            $data + ['reader_ip' => $ip, 'turnstile' => $turnstile],
            JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES,
        );
        $time = ($this->clock)();
        $answer = $this->transport->send($this->url . $way, [
            'Content-Type: application/json',
            'Accept: application/json',
            'X-Newsletter-Time: ' . $time,
            'X-Newsletter-Signature: ' . Signature::compute($this->key->value(), $time, $body),
        ], $body, $this->timeoutMs);
        return self::evaluate((int)$answer['status'], (string)$answer['body']);
    }

    private static function evaluate(int $status, string $body): Result
    {
        $data = json_decode($body, true);
        $data = is_array($data) ? $data : [];
        $error = is_string($data['error'] ?? null) ? $data['error'] : '';
        $field = is_string($data['field'] ?? null) ? $data['field'] : null;
        // `message` is shown to the reader, therefore German.
        return match (true) {
            $status === 200 => new Result(true, 200, immediate: ($data['immediate'] ?? null) === true),
            $status === 422 => new Result(false, 422, $field, $error !== '' ? $error : 'Bitte prüfen Sie Ihre Eingaben.'),
            $status === 429 => new Result(false, 429, null, 'Zu viele Versuche. Bitte warten Sie einen Moment und versuchen Sie es dann noch einmal.'),
            $status === 503 => new Result(false, 503, null, $error !== '' && $error !== 'unavailable' ? $error : 'Die Anmeldung ist gerade nicht möglich. Bitte versuchen Sie es später noch einmal.'),
            in_array($status, [400, 401, 404], true) => throw new RejectedException(
                'the newsletter system rejects the request (' . $status . ($error !== '' ? ', ' . $error : '') . '): check the key, the server clock and the address'
            ),
            default => throw new TransportException('the newsletter system answers with ' . $status),
        };
    }
}
