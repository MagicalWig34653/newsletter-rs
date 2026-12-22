-- Card CE415332 (Lino 21.12. 12:47 and 14:25): senders next to the mail servers. A sender is name, address, reply-to,
-- the mail server it goes out over and its DKIM way; a mail server is only the access. A newsletter chooses a sender
-- (one default of all, another one per newsletter), as it chose a mail server before (card 9BF35111).
-- Nobody sends differently afterwards: every mail server becomes one sender with its name, address and reply-to.
-- Only additions: the sender columns of `mailserver`, `mailserver.standard` and
-- `mandanten.default_global_mailserver_id` stay until the clean-up, so the previous image keeps running.

CREATE TABLE senders (
    id               BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    name             VARCHAR(200) NOT NULL,
    address          VARCHAR(254) NOT NULL,
    reply_to         VARCHAR(254) NOT NULL DEFAULT '',
    mail_server_id   BIGINT UNSIGNED NOT NULL,
    -- 'own': the program signs with its own key; 'provider': the mail provider signs, only checked.
    dkim_mode        ENUM('own', 'provider') NOT NULL DEFAULT 'provider',
    dkim_selector    VARCHAR(63) NULL,
    -- Encrypted like the mail server passwords (PKCS#1 PEM); never shown.
    dkim_private_key TEXT NULL,
    -- Base64 of the public key (the p= of the DNS entry).
    dkim_public_key  TEXT NULL,
    is_default       TINYINT NULL,
    -- Result of the last DNS check, so lists need no DNS lookup.
    dns_state        ENUM('ready', 'incomplete', 'unchecked') NOT NULL DEFAULT 'unchecked',
    dns_missing      VARCHAR(200) NOT NULL DEFAULT '',
    dns_checked_at   DATETIME(3) NULL,
    migrated_from    BIGINT UNSIGNED NULL,
    created_at       DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    updated_at       DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    UNIQUE KEY senders_one_default (is_default),
    KEY senders_mail_server (mail_server_id),
    CONSTRAINT senders_mail_server_fk FOREIGN KEY (mail_server_id) REFERENCES mailserver (id)
);

ALTER TABLE mandanten ADD COLUMN sender_id BIGINT UNSIGNED NULL;

INSERT INTO senders (name, address, reply_to, mail_server_id, is_default, migrated_from, created_at, updated_at)
SELECT m.absender_name, m.absender_adresse, m.antwort_an, m.id, IF(m.standard = 1, 1, NULL), m.id, m.created_at,
       m.updated_at
FROM mailserver m
ORDER BY m.id;

UPDATE mandanten k JOIN senders s ON s.migrated_from = k.default_global_mailserver_id
SET k.sender_id = s.id;

-- The sender a customer sends with: its own choice, else the default of all.
CREATE OR REPLACE VIEW customer_senders AS
SELECT k.id AS customer_id, s.*
FROM mandanten k
JOIN senders s ON s.id = COALESCE(k.sender_id, (SELECT d.id FROM senders d WHERE d.is_default = 1));

-- Every customer sees every server. The sender fields are the customer's sender if it goes out over this server,
-- else the first sender of the server (old drafts on another server), else the server's old columns.
-- `is_default`: the server of the customer's sender.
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
       p.id AS sender_id, p.dkim_mode, p.dkim_selector, p.dkim_private_key
FROM mandanten k
CROSS JOIN mailserver m
LEFT JOIN senders p ON p.id = COALESCE(
    (SELECT c.id FROM customer_senders c WHERE c.customer_id = k.id AND c.mail_server_id = m.id),
    (SELECT MIN(x.id) FROM senders x WHERE x.mail_server_id = m.id));
