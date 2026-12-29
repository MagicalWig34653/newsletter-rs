-- Domain cards on "Domains & Website" (card 3E4351D2). A row holds what was added by hand (the three purposes) and the
-- last DNS result. What uses a domain is not stored: it follows from senders, the address in mails and the forms.
CREATE TABLE domains (
    customer_id     BIGINT UNSIGNED NOT NULL,
    name_ascii      VARCHAR(253) NOT NULL,
    name            VARCHAR(253) NOT NULL,
    for_sender      BOOLEAN NOT NULL DEFAULT FALSE,
    for_links       BOOLEAN NOT NULL DEFAULT FALSE,
    for_website     BOOLEAN NOT NULL DEFAULT FALSE,
    checked_at      DATETIME(3) NULL,
    succeeded_at    DATETIME(3) NULL,
    results         MEDIUMTEXT NULL,
    PRIMARY KEY (customer_id, name_ascii),
    CONSTRAINT fk_domains_customer FOREIGN KEY (customer_id) REFERENCES mandanten (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
