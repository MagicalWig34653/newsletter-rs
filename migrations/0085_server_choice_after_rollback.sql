-- Card 069805FA / 378860DB: the previous version stores the choice of a mail server in
-- `mandanten.default_global_mailserver_id`; since 0073 the choice is `sender_id`. This version keeps the old column in
-- step and remembers in `server_choice_seen` what it wrote. A different value there was written by the previous
-- version after a rollback and then counts.
ALTER TABLE mandanten
    ADD COLUMN server_choice_seen BIGINT UNSIGNED NULL,
    ADD CONSTRAINT mandanten_server_choice_seen FOREIGN KEY (server_choice_seen)
        REFERENCES mailserver (id) ON DELETE SET NULL;

UPDATE mandanten k LEFT JOIN senders s ON s.id = k.sender_id
SET k.default_global_mailserver_id = s.mail_server_id, k.server_choice_seen = s.mail_server_id;

CREATE OR REPLACE VIEW customer_senders AS
SELECT k.id AS customer_id, s.*
FROM mandanten k
JOIN senders s ON s.id = COALESCE(
    IF(k.default_global_mailserver_id <=> k.server_choice_seen, k.sender_id,
       (SELECT MIN(x.id) FROM senders x WHERE x.mail_server_id = k.default_global_mailserver_id)),
    (SELECT d.id FROM senders d WHERE d.is_default = 1));
