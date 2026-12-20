-- Shared mail servers (card E452AA2C, docs/konzept/global-mail-servers.pdf): a row without a customer belongs to the
-- operator. Customers may use it when it is released for all or for them. Only additions, so the previous image keeps
-- running.
ALTER TABLE mailserver
    MODIFY COLUMN mandant_id BIGINT UNSIGNED NULL DEFAULT 1,
    ADD COLUMN all_customers TINYINT UNSIGNED NOT NULL DEFAULT 0;

-- Per customer: the release of a global server and the sender this customer uses on it (NULL = the server's own).
CREATE TABLE mailserver_customers (
    mailserver_id  BIGINT UNSIGNED NOT NULL,
    customer_id    BIGINT UNSIGNED NOT NULL,
    released       TINYINT UNSIGNED NOT NULL DEFAULT 0,
    sender_name    VARCHAR(200) NULL,
    sender_address VARCHAR(254) NULL,
    reply_to       VARCHAR(254) NULL,
    PRIMARY KEY (mailserver_id, customer_id),
    CONSTRAINT mailserver_customers_server FOREIGN KEY (mailserver_id) REFERENCES mailserver (id) ON DELETE CASCADE,
    CONSTRAINT mailserver_customers_customer FOREIGN KEY (customer_id) REFERENCES mandanten (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- The global server a customer chose as default; it takes precedence over the own server marked as default.
ALTER TABLE mandanten
    ADD COLUMN default_global_mailserver_id BIGINT UNSIGNED NULL,
    ADD CONSTRAINT mandanten_default_global_mailserver FOREIGN KEY (default_global_mailserver_id)
        REFERENCES mailserver (id) ON DELETE SET NULL;

-- The one answer to "which mail servers does a customer have, with which sender, and which is the default".
CREATE VIEW customer_mailservers AS
SELECT k.id AS customer_id, m.id, m.bezeichnung, m.host, m.port, m.tls, m.benutzer, m.passwort,
       COALESCE(mc.sender_name, m.absender_name) AS absender_name,
       COALESCE(mc.sender_address, m.absender_adresse) AS absender_adresse,
       COALESCE(mc.reply_to, m.antwort_an) AS antwort_an,
       m.pro_minute, m.pro_stunde, m.pro_tag, m.updated_at,
       (m.mandant_id IS NULL) AS is_global,
       (CASE WHEN k.default_global_mailserver_id IS NULL THEN m.mandant_id IS NOT NULL AND m.standard IS NOT NULL
             ELSE m.id = k.default_global_mailserver_id END) AS is_default
FROM mandanten k
JOIN mailserver m ON m.mandant_id = k.id OR m.mandant_id IS NULL
LEFT JOIN mailserver_customers mc ON mc.mailserver_id = m.id AND mc.customer_id = k.id
WHERE m.mandant_id IS NOT NULL OR m.all_customers = 1 OR mc.released = 1;
