<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter\Exception;

/** The newsletter system rejects the request (key, clock, reader IP or way not set up): please check the setup. */
class RejectedException extends NewsletterException
{
}
