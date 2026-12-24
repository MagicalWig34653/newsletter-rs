-- Consent proofs stay complete (cards 1F1EAA95, 069805FA, B707C666). Only additions, so the previous image keeps
-- running.

-- The sentence next to the tick box the person agreed to (forms without a tag); tags keep it in `tag_anmeldungen`.
ALTER TABLE abos
    ADD COLUMN consent_wording TEXT NULL,
    ADD COLUMN request_consent_wording TEXT NULL;

-- A subscription as it was before a new confirmation replaced it.
CREATE TABLE consent_history (
    id                   BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    contact_id           BIGINT UNSIGNED NOT NULL,
    newsletter_id        BIGINT UNSIGNED NOT NULL,
    source               VARCHAR(64) NOT NULL DEFAULT '',
    consent_text_version VARCHAR(64) NULL,
    consent_wording      TEXT NULL,
    signup_at            DATETIME(3) NULL,
    signup_ip            VARCHAR(45) NULL,
    confirmed_at         DATETIME(3) NULL,
    confirm_ip           VARCHAR(45) NULL,
    unsubscribed_at      DATETIME(3) NULL,
    KEY consent_history_contact (contact_id),
    CONSTRAINT consent_history_contact_fk FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- A public confirmation mail that failed is sent again from the queue: one row per newsletter, with the confirm
-- address of the form it came from.
ALTER TABLE confirmation_queue
    ADD COLUMN newsletter_id BIGINT UNSIGNED NOT NULL DEFAULT 0,
    ADD COLUMN confirm_base VARCHAR(512) NULL,
    ADD UNIQUE KEY confirmation_queue_target_newsletter (contact_id, tag_id, newsletter_id),
    DROP INDEX confirmation_queue_target;
