<?php
// SPDX-License-Identifier: MIT
declare(strict_types=1);

namespace Newsletter\Exception;

/** Set up wrongly (address, key, reader IP): an error in the website's code, not the reader's. */
class ConfigurationException extends NewsletterException
{
}
