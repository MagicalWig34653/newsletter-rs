<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter\Exception;

/** Falsch eingerichtet (Adresse, Schlüssel, Leser-IP): ein Fehler im Code der Website, nicht beim Leser. */
class KonfigurationException extends NewsletterException
{
}
