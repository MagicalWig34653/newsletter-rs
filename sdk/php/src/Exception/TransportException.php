<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter\Exception;

/** Newsletter-System nicht erreichbar oder Fehler dort: dem Leser „später noch einmal“ anzeigen. */
class TransportException extends NewsletterException
{
}
