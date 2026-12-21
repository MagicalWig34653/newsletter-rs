-- Card 9BF35111 (Lino 20.12. 22:04): every mail server belongs to the installation, exactly one is the default, a
-- customer (the future newsletter) may be assigned another one. Nobody sends differently afterwards (docs/entscheidungen.md,
-- "Ein Standard-Mailserver, Zuweisung je Newsletter"). Only additions: mailserver_customers, all_customers and the
-- old unique key stay until the clean-up, so the previous image keeps running.

ALTER TABLE mailserver
    MODIFY COLUMN mandant_id BIGINT UNSIGNED NULL DEFAULT NULL,
    ADD COLUMN copied_from BIGINT UNSIGNED NULL,
    ADD COLUMN copied_for BIGINT UNSIGNED NULL;

-- 1. A customer's own sender on a shared server becomes a server of its own: same access, that sender.
INSERT INTO mailserver (mandant_id, bezeichnung, host, port, tls, benutzer, passwort, absender_name, absender_adresse,
                        antwort_an, pro_minute, pro_stunde, pro_tag, standard, all_customers, created_at, updated_at,
                        copied_from, copied_for)
SELECT NULL, LEFT(CONCAT(m.bezeichnung, ' – ', k.name), 100), m.host, m.port, m.tls, m.benutzer, m.passwort,
       COALESCE(mc.sender_name, m.absender_name), COALESCE(mc.sender_address, m.absender_adresse),
       COALESCE(mc.reply_to, m.antwort_an), m.pro_minute, m.pro_stunde, m.pro_tag, NULL, 0, m.created_at,
       m.updated_at, m.id, k.id
FROM mailserver_customers mc
JOIN mailserver m ON m.id = mc.mailserver_id
JOIN mandanten k ON k.id = mc.customer_id
WHERE m.mandant_id IS NULL AND (mc.released = 1 OR m.all_customers = 1)
  AND (mc.sender_name IS NOT NULL OR mc.sender_address IS NOT NULL OR mc.reply_to IS NOT NULL);

UPDATE mandanten k JOIN mailserver c ON c.copied_from = k.default_global_mailserver_id AND c.copied_for = k.id
SET k.default_global_mailserver_id = c.id;
-- Finished sends keep the server of their report.
UPDATE campaigns x JOIN mailserver c ON c.copied_from = x.mailserver_id AND c.copied_for = x.mandant_id
SET x.mailserver_id = c.id
WHERE x.status <> 'done';
UPDATE newsletters n JOIN mailserver c ON c.copied_from = n.mailserver_id AND c.copied_for = n.mandant_id
SET n.mailserver_id = c.id;

-- 2. A customer that sent over its own default keeps it as its assignment.
UPDATE mandanten k JOIN mailserver m ON m.mandant_id = k.id AND m.standard = 1
SET k.default_global_mailserver_id = m.id
WHERE k.default_global_mailserver_id IS NULL;

-- 3. The default of all: the server the first customer sent over (else the oldest one). It needs no assignment.
SET @installation_default := COALESCE(
    (SELECT default_global_mailserver_id FROM mandanten WHERE default_global_mailserver_id IS NOT NULL
     ORDER BY id LIMIT 1),
    (SELECT MIN(id) FROM mailserver));
UPDATE mailserver SET standard = NULL, mandant_id = NULL;
UPDATE mailserver SET standard = 1 WHERE id = @installation_default;
UPDATE mandanten SET default_global_mailserver_id = NULL WHERE default_global_mailserver_id = @installation_default;

ALTER TABLE mailserver
    DROP COLUMN copied_from,
    DROP COLUMN copied_for,
    ADD UNIQUE KEY mailserver_one_default (standard);

-- Every customer sees every server. `is_default`: the server it sends over (its assignment, else the default of all).
CREATE OR REPLACE VIEW customer_mailservers AS
SELECT k.id AS customer_id, m.id, m.bezeichnung AS label, m.host, m.port, m.tls, m.benutzer AS username,
       m.passwort AS password, m.absender_name AS sender_name, m.absender_adresse AS sender_address,
       m.antwort_an AS reply_to, m.pro_minute AS per_minute, m.pro_stunde AS per_hour, m.pro_tag AS per_day,
       m.updated_at,
       1 AS is_global,
       (m.id <=> COALESCE(k.default_global_mailserver_id, (SELECT d.id FROM mailserver d WHERE d.standard = 1)))
           AS is_default,
       (m.standard IS NOT NULL) AS is_installation_default
FROM mandanten k
CROSS JOIN mailserver m;
