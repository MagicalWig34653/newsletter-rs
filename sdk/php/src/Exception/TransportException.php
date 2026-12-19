<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter\Exception;

/** Newsletter system unreachable or failing: show the reader "please try again later". */
class TransportException extends NewsletterException
{
}
