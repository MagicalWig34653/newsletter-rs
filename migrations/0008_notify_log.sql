-- Bestätigungs- und Abmelde-Link-Mails je Empfänger (Audit F3): Grundlage der Grenze je Empfänger.
-- Einträge älter als zwei Tage werden beim Schreiben laufend entfernt.
CREATE TABLE notify_log (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    contact_id BIGINT UNSIGNED NOT NULL,
    kind       VARCHAR(16) NOT NULL,
    sent_at    DATETIME(3) NOT NULL,
    KEY notify_recent (contact_id, kind, sent_at),
    KEY notify_old (sent_at),
    CONSTRAINT notify_contact FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
