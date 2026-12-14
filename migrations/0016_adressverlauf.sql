-- Verlauf der Adresswechsel eines Empfängers. Anmeldung und Einwilligung am Kontakt bleiben dabei unverändert.
-- `confirm_ip` ist leer, wenn eine nie bestätigte Adresse ohne Bestätigung ersetzt wurde.
CREATE TABLE email_changes (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    contact_id BIGINT UNSIGNED NOT NULL,
    at         DATETIME(3) NOT NULL,
    old_email  VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,
    new_email  VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,
    confirm_ip VARCHAR(45) NULL,
    CONSTRAINT email_changes_contact FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
