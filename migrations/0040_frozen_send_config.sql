-- Card E452AA2C: an approved send keeps the sender it was tested with (shared servers), a finished report keeps the
-- server name, and a send is paused when the operator changes where its server connects to.
ALTER TABLE campaigns
    ADD COLUMN approved_config TEXT NULL,
    ADD COLUMN server_label VARCHAR(200) NULL,
    ADD COLUMN pause_reason VARCHAR(40) NULL;

-- English column names (code is English only); the content is the view of 0039.
CREATE OR REPLACE VIEW customer_mailservers AS
SELECT k.id AS customer_id, m.id, m.bezeichnung AS label, m.host, m.port, m.tls, m.benutzer AS username,
       m.passwort AS password,
       COALESCE(mc.sender_name, m.absender_name) AS sender_name,
       COALESCE(mc.sender_address, m.absender_adresse) AS sender_address,
       COALESCE(mc.reply_to, m.antwort_an) AS reply_to,
       m.pro_minute AS per_minute, m.pro_stunde AS per_hour, m.pro_tag AS per_day, m.updated_at,
       (m.mandant_id IS NULL) AS is_global,
       (CASE WHEN k.default_global_mailserver_id IS NULL THEN m.mandant_id IS NOT NULL AND m.standard IS NOT NULL
             ELSE m.id = k.default_global_mailserver_id END) AS is_default
FROM mandanten k
JOIN mailserver m ON m.mandant_id = k.id OR m.mandant_id IS NULL
LEFT JOIN mailserver_customers mc ON mc.mailserver_id = m.id AND mc.customer_id = k.id
WHERE m.mandant_id IS NOT NULL OR m.all_customers = 1 OR mc.released = 1;
