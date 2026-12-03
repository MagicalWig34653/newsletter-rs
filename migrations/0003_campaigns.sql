-- Newsletter und ihre Sendungen (eine je Kontakt). Der Status 'sending' markiert eine Sendung,
-- die gerade an den Mailserver geht; bleibt sie nach einem Absturz hängen, wird sie nicht erneut gesendet.
CREATE TABLE campaigns (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    subject     VARCHAR(255) NOT NULL,
    body_text   MEDIUMTEXT NOT NULL,
    body_html   MEDIUMTEXT NULL,
    status      VARCHAR(16) NOT NULL DEFAULT 'draft',
    created_at  DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    approved_at DATETIME(3) NULL,
    finished_at DATETIME(3) NULL,
    CONSTRAINT campaigns_status CHECK (status IN ('draft', 'approved', 'sending', 'paused', 'done'))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE deliveries (
    id              BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    campaign_id     BIGINT UNSIGNED NOT NULL,
    contact_id      BIGINT UNSIGNED NOT NULL,
    status          VARCHAR(16) NOT NULL DEFAULT 'pending',
    attempts        INT UNSIGNED NOT NULL DEFAULT 0,
    next_attempt_at DATETIME(3) NOT NULL,
    locked_at       DATETIME(3) NULL,
    last_error      VARCHAR(1000) NULL,
    sent_at         DATETIME(3) NULL,
    CONSTRAINT deliveries_status CHECK (status IN ('pending', 'sending', 'sent', 'failed', 'skipped')),
    UNIQUE KEY deliveries_once (campaign_id, contact_id),
    KEY deliveries_due (status, next_attempt_at),
    KEY deliveries_sent (sent_at),
    CONSTRAINT deliveries_campaign FOREIGN KEY (campaign_id) REFERENCES campaigns (id) ON DELETE CASCADE,
    CONSTRAINT deliveries_contact FOREIGN KEY (contact_id) REFERENCES contacts (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
