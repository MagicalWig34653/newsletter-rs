-- Anmeldung mit E-Mail und Passwort, freiwillige zweite Stufe (Authenticator-App), gemerkte Geräte
-- (Karte CE6D8F74). Nur neue Spalten mit NULL und neue Tabellen, damit der Rückweg auf das alte Abbild geht.

ALTER TABLE users
    ADD COLUMN passwort_hash VARCHAR(255) CHARACTER SET ascii NULL,
    -- Verschlüsselt mit NEWSLETTER_ENCRYPTION_KEY; aktiv erst, wenn totp_seit gesetzt ist.
    ADD COLUMN totp_geheimnis VARCHAR(255) NULL,
    ADD COLUMN totp_seit DATETIME(3) NULL,
    -- Letzter angenommener Zeitschritt: ein Code der App gilt nur einmal.
    ADD COLUMN totp_schritt BIGINT NULL;

CREATE TABLE totp_codes (
    id        BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id   BIGINT UNSIGNED NOT NULL,
    code_hash CHAR(64) CHARACTER SET ascii NOT NULL,
    used_at   DATETIME(3) NULL,
    KEY totp_codes_user (user_id),
    CONSTRAINT totp_codes_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Zweiter Schritt einer Anmeldung: Passwort war richtig, es fehlt noch der Code (Mail oder App).
CREATE TABLE anmelde_vorgaenge (
    id           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    token_hash   CHAR(64) CHARACTER SET ascii NOT NULL,
    user_id      BIGINT UNSIGNED NOT NULL,
    -- NULL: Code aus der Authenticator-App, sonst Hash des Mail-Codes.
    code_hash    CHAR(64) CHARACTER SET ascii NULL,
    expires_at   DATETIME(3) NOT NULL,
    fehlversuche INT UNSIGNED NOT NULL DEFAULT 0,
    used_at      DATETIME(3) NULL,
    UNIQUE KEY anmelde_vorgaenge_token (token_hash),
    CONSTRAINT anmelde_vorgaenge_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE geraete (
    id           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id      BIGINT UNSIGNED NOT NULL,
    token_hash   CHAR(64) CHARACTER SET ascii NOT NULL,
    art          VARCHAR(64) NOT NULL,
    -- 1: braucht 90 Tage keinen Mail-Code; 0: nur bekannt (keine Hinweis-Mail mehr).
    merken       TINYINT NOT NULL,
    created_at   DATETIME(3) NOT NULL,
    last_used_at DATETIME(3) NOT NULL,
    expires_at   DATETIME(3) NOT NULL,
    UNIQUE KEY geraete_token (token_hash),
    KEY geraete_user (user_id),
    CONSTRAINT geraete_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
