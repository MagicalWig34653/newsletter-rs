-- Angemeldete Geräte, erneute Bestätigung vor sensiblen Änderungen und Wechsel der Anmelde-Adresse
-- (Konzept Mehrfach-Newsletter, Abschnitt 9). Nur neue Spalten mit NULL und eine neue Tabelle, damit der
-- vorherige Stand nach einem Rückweg weiterläuft. 0021 ist für die nächste Stufe des Konzepts frei gelassen.
ALTER TABLE sessions
    -- Kurzer Gerätename ("iPhone", "Mac"); die Browser-Kennung selbst wird nicht gespeichert.
    ADD COLUMN device VARCHAR(32) NULL,
    -- Wann der Passkey in dieser Sitzung zuletzt geprüft wurde.
    ADD COLUMN confirmed_at DATETIME(3) NULL;

-- Neue Anmelde-Adresse, die erst über den Link an sie selbst gilt; gespeichert wird nur der Hash.
CREATE TABLE login_email_changes (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id    BIGINT UNSIGNED NOT NULL,
    token_hash CHAR(64) CHARACTER SET ascii NOT NULL,
    email      VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,
    expires_at DATETIME(3) NOT NULL,
    used_at    DATETIME(3) NULL,
    UNIQUE KEY login_email_changes_token (token_hash),
    CONSTRAINT lec_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
