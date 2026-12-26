-- Card 82918C5C: every confirmation mail has its own mark, so that a bounce or a refusal finds the address again.
-- Only additions, so the previous image keeps running.

CREATE TABLE confirmation_mails (
    mark           CHAR(32) NOT NULL PRIMARY KEY,
    contact_id     BIGINT UNSIGNED NOT NULL,
    mail_server_id BIGINT UNSIGNED NOT NULL,
    -- The address the mail went to; the person may have another one by now.
    email_norm     VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,
    sent_at        DATETIME(3) NOT NULL,
    failed_at      DATETIME(3) NULL,
    failure_detail VARCHAR(500) NULL,
    KEY confirmation_mails_contact (contact_id, email_norm, sent_at),
    CONSTRAINT confirmation_mails_contact_fk FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE
);
