<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter\Exception;

/** Das Newsletter-System lehnt die Anfrage ab (Schlüssel, Uhrzeit, Leser-IP oder Weg nicht eingerichtet): bitte Einrichtung prüfen. */
class AbgelehntException extends NewsletterException
{
}
