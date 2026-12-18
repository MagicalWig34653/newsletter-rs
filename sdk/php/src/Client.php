<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter;

use Newsletter\Exception\AbgelehntException;
use Newsletter\Exception\KonfigurationException;
use Newsletter\Exception\TransportException;

/**
 * Reicht Newsletter-Anmeldungen und Vormerkungen vom Server der Website an das Newsletter-System weiter.
 *
 * Der Leser spricht nur mit der Website; die Adresse des Newsletter-Systems bleibt verborgen. Jede Anfrage ist mit dem
 * gemeinsamen Schlüssel signiert und trägt die IP des Lesers und seine Turnstile-Antwort. Das Newsletter-System prüft
 * Turnstile selbst, mit der IP des Lesers, und speichert diese IP als Nachweis der Anmeldung.
 */
final class Client
{
    private const PFAD = '/api/website/';

    private readonly string $url;
    private readonly Transport $transport;
    /** @var \Closure(): int */
    private readonly \Closure $uhr;

    /**
     * @param string $basisUrl Adresse des Newsletter-Systems, z. B. `https://news.example.org` (https; http nur für localhost)
     * @param list<string> $vertrauteProxys eigene Proxys vor dem Website-Server (siehe {@see LeserIp})
     * @param string $proxyKopf Kopfzeile dieser Proxys mit der Leser-IP
     * @param callable(): int|null $uhr Unix-Zeit (für Tests)
     */
    public function __construct(
        string $basisUrl,
        private readonly Schluessel $schluessel,
        ?Transport $transport = null,
        ?callable $uhr = null,
        private readonly array $vertrauteProxys = [],
        private readonly string $proxyKopf = 'X-Forwarded-For',
        private readonly int $timeoutMs = 15_000,
    ) {
        $basis = rtrim($basisUrl, '/');
        $teile = parse_url($basis);
        $schema = strtolower((string)($teile['scheme'] ?? ''));
        $host = strtolower((string)($teile['host'] ?? ''));
        $lokal = in_array($host, ['localhost', '127.0.0.1', '[::1]', '::1'], true);
        if ($host === '' || !($schema === 'https' || ($schema === 'http' && $lokal))) {
            throw new KonfigurationException('Adresse des Newsletter-Systems braucht https (http nur für localhost)');
        }
        if (isset($teile['user']) || isset($teile['query']) || isset($teile['fragment'])) {
            throw new KonfigurationException('Adresse des Newsletter-Systems ohne Zugangsdaten, Parameter oder Anker');
        }
        $this->url = $basis . self::PFAD;
        $this->transport = $transport ?? new CurlTransport();
        $this->uhr = $uhr === null ? static fn(): int => time() : \Closure::fromCallable($uhr);
    }

    /**
     * Meldet einen Leser an. Bei `ok` ist die Bestätigungs-Mail unterwegs (Double-Opt-in), oder mit `sofort` gilt die
     * Anmeldung schon (Formular ohne Bestätigungs-Mail).
     *
     * @param string $turnstile Antwort des Turnstile-Widgets (`cf-turnstile-response`)
     * @param string $quelle Herkunft, z. B. `website-fusszeile` (Standard `website`)
     * @param string $honeypot Inhalt eines versteckten Feldes; gefüllt = Programm, es passiert nichts
     * @param string|null $leserIp IP des Lesers; null = aus `$_SERVER` über {@see LeserIp}
     * @throws KonfigurationException|AbgelehntException|TransportException
     */
    public function anmelden(
        string $email,
        bool $einwilligung,
        string $turnstile,
        string $quelle = '',
        string $honeypot = '',
        ?string $leserIp = null,
    ): Ergebnis {
        return $this->senden('anmelden', [
            'email' => $email,
            'einwilligung' => $einwilligung,
            'website' => $honeypot,
            'quelle' => $quelle,
        ], $turnstile, $leserIp);
    }

    /**
     * Merkt einen Leser für ein Angebot vor (Interessentenliste), ohne ihn zum Newsletter anzumelden. Erst der Klick in
     * der Bestätigungs-Mail setzt den Tag, außer der Tag verlangt keine (`sofort`). `ok` heißt angenommen, nicht in
     * jedem Fall verschickt (siehe README).
     *
     * Die Texte des Formulars stellt die Website: Sie übergibt, welcher Version der Leser zugestimmt hat; das
     * Newsletter-System protokolliert sie als Nachweis.
     *
     * @param string $tag Kennung des Tags (aus der Verwaltung des Newsletter-Systems)
     * @param string $einwilligungVersion Version der angezeigten Einwilligung (1 bis 64 Zeichen)
     * @param string $turnstile Antwort des Turnstile-Widgets (`cf-turnstile-response`)
     * @param string $einwilligungText angezeigter Wortlaut (bis 1000 Zeichen)
     * @param string $quelle Herkunft, z. B. `website-angebot` (Standard `website`)
     * @param string $honeypot Inhalt eines versteckten Feldes; gefüllt = Programm, es passiert nichts
     * @param string|null $leserIp IP des Lesers; null = aus `$_SERVER` über {@see LeserIp}
     * @throws KonfigurationException|AbgelehntException|TransportException
     */
    public function vormerken(
        string $tag,
        string $email,
        bool $einwilligung,
        string $einwilligungVersion,
        string $turnstile,
        string $einwilligungText = '',
        string $quelle = '',
        string $honeypot = '',
        ?string $leserIp = null,
    ): Ergebnis {
        return $this->senden('interesse', [
            'tag' => $tag,
            'email' => $email,
            'einwilligung' => $einwilligung,
            'einwilligung_version' => $einwilligungVersion,
            'einwilligung_text' => $einwilligungText,
            'website' => $honeypot,
            'quelle' => $quelle,
        ], $turnstile, $leserIp);
    }

    public static function forWebsite(string $baseUrl, string $websiteKey): self
    {
        return new self($baseUrl, Schluessel::ausText($websiteKey));
    }

    /** @return array{ok: bool, immediate: bool, message: string} */
    public function submitForm(
        string $formId,
        string $email,
        bool $consent,
        string $consentText,
        string $turnstile = '',
        string $honeypot = '',
        ?string $readerIp = null,
    ): array {
        $result = $this->senden('forms', [
            'form_id' => $formId,
            'email' => $email,
            'consent' => $consent,
            'consent_text' => $consentText,
            'website' => $honeypot,
        ], $turnstile, $readerIp);
        return ['ok' => $result->ok, 'immediate' => $result->sofort, 'message' => $result->meldung];
    }

    /** @param array<string, string|bool> $daten */
    private function senden(string $weg, array $daten, string $turnstile, ?string $leserIp): Ergebnis
    {
        $ip = $leserIp === null
            ? LeserIp::ermitteln($_SERVER, $this->vertrauteProxys, $this->proxyKopf)
            : LeserIp::normalisieren(trim($leserIp));
        if ($ip === null) {
            throw new KonfigurationException('IP des Lesers fehlt oder ist ungültig');
        }
        $body = json_encode(
            $daten + ['leser_ip' => $ip, 'turnstile' => $turnstile],
            JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES,
        );
        $zeit = ($this->uhr)();
        $antwort = $this->transport->senden($this->url . $weg, [
            'Content-Type: application/json',
            'Accept: application/json',
            'X-Newsletter-Zeit: ' . $zeit,
            'X-Newsletter-Signatur: ' . Signatur::berechne($this->schluessel->wert(), $zeit, $body),
        ], $body, $this->timeoutMs);
        return self::auswerten((int)$antwort['status'], (string)$antwort['body']);
    }

    private static function auswerten(int $status, string $body): Ergebnis
    {
        $daten = json_decode($body, true);
        $daten = is_array($daten) ? $daten : [];
        $fehler = is_string($daten['fehler'] ?? null) ? $daten['fehler'] : '';
        $feld = is_string($daten['feld'] ?? null) ? $daten['feld'] : null;
        return match (true) {
            $status === 200 => new Ergebnis(true, 200, sofort: ($daten['sofort'] ?? null) === true),
            $status === 422 => new Ergebnis(false, 422, $feld, $fehler !== '' ? $fehler : 'Bitte prüfen Sie Ihre Eingaben.'),
            $status === 429 => new Ergebnis(false, 429, null, 'Zu viele Versuche. Bitte warten Sie einen Moment und versuchen Sie es dann noch einmal.'),
            $status === 503 => new Ergebnis(false, 503, null, $fehler !== '' ? $fehler : 'Die Anmeldung ist gerade nicht möglich. Bitte versuchen Sie es später noch einmal.'),
            in_array($status, [400, 401, 404], true) => throw new AbgelehntException(
                'Newsletter-System lehnt ab (' . $status . ($fehler !== '' ? ', ' . $fehler : '') . '): Schlüssel, Uhrzeit des Servers und Adresse prüfen'
            ),
            default => throw new TransportException('Newsletter-System antwortet mit ' . $status),
        };
    }
}
