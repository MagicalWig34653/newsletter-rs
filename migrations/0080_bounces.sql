-- Card A4F0A6C5: bounces are read from a mailbox of each mail server (IMAP, read only) and matched to the delivery
-- they belong to. Only additions, so the previous image keeps running.

ALTER TABLE mailserver
    ADD COLUMN bounce_host     VARCHAR(255) NULL,
    ADD COLUMN bounce_port     SMALLINT UNSIGNED NULL,
    ADD COLUMN bounce_tls      VARCHAR(10) NULL,
    ADD COLUMN bounce_username VARCHAR(254) NULL,
    -- Encrypted like the SMTP password.
    ADD COLUMN bounce_password TEXT NULL,
    ADD COLUMN bounce_checked_at DATETIME(3) NULL,
    ADD COLUMN bounce_error    VARCHAR(500) NULL;

ALTER TABLE deliveries
    -- Random mark that goes out with the mail and comes back in its bounce.
    ADD COLUMN tracking_id   CHAR(32) NULL,
    ADD COLUMN bounced_at    DATETIME(3) NULL,
    ADD COLUMN bounce_detail VARCHAR(500) NULL,
    ADD KEY deliveries_tracking (tracking_id);

-- What was already looked at, per folder of the mailbox.
CREATE TABLE bounce_folders (
    mail_server_id BIGINT UNSIGNED NOT NULL,
    folder         VARCHAR(255) NOT NULL,
    uid_validity   INT UNSIGNED NOT NULL,
    last_uid       INT UNSIGNED NOT NULL,
    PRIMARY KEY (mail_server_id, folder),
    CONSTRAINT bounce_folders_mail_server_fk FOREIGN KEY (mail_server_id) REFERENCES mailserver (id) ON DELETE CASCADE
);

CREATE OR REPLACE VIEW customer_mailservers AS
SELECT k.id AS customer_id, m.id, m.bezeichnung AS label, m.host, m.port, m.tls, m.benutzer AS username,
       m.passwort AS password,
       COALESCE(p.name, m.absender_name) AS sender_name,
       COALESCE(p.address, m.absender_adresse) AS sender_address,
       COALESCE(p.reply_to, m.antwort_an) AS reply_to,
       m.pro_minute AS per_minute, m.pro_stunde AS per_hour, m.pro_tag AS per_day,
       m.updated_at,
       1 AS is_global,
       (m.id <=> (SELECT c.mail_server_id FROM customer_senders c WHERE c.customer_id = k.id)) AS is_default,
       (m.id <=> (SELECT d.mail_server_id FROM senders d WHERE d.is_default = 1)) AS is_installation_default,
       p.id AS sender_id, p.dkim_mode, p.dkim_selector, p.dkim_private_key,
       m.bounce_username
FROM mandanten k
CROSS JOIN mailserver m
LEFT JOIN senders p ON p.id = COALESCE(
    (SELECT c.id FROM customer_senders c WHERE c.customer_id = k.id AND c.mail_server_id = m.id),
    (SELECT MIN(x.id) FROM senders x WHERE x.mail_server_id = m.id));
