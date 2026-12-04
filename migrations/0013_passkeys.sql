-- Anmeldung per Passkey statt Passwort (Entscheidung 4.12.): Passkeys je Benutzer, einmalige Challenges,
-- Einrichtungslinks (Einladung, erster Verwalter, Wiederherstellung). Ein Passwort gibt es nicht mehr;
-- es kann später als eigene Stufe für Kunden-Logins dazukommen.
ALTER TABLE users
    DROP COLUMN password_hash,
    -- Zufällige Kennung für WebAuthn (user.id), damit Geräte keine Datenbank-ID sehen.
    ADD COLUMN webauthn_handle CHAR(32) CHARACTER SET ascii NULL,
    ADD UNIQUE KEY users_webauthn (webauthn_handle);

RENAME TABLE password_resets TO setup_links;

CREATE TABLE passkeys (
    id            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id       BIGINT UNSIGNED NOT NULL,
    -- Credential-ID base64url (höchstens 1023 Bytes laut WebAuthn).
    credential_id VARCHAR(1400) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
    -- Öffentlicher Schlüssel P-256 (SEC1, unkomprimiert).
    public_key    VARBINARY(65) NOT NULL,
    sign_count    INT UNSIGNED NOT NULL DEFAULT 0,
    name          VARCHAR(64) NOT NULL,
    created_at    DATETIME(3) NOT NULL,
    last_used_at  DATETIME(3) NULL,
    UNIQUE KEY passkeys_credential (credential_id),
    KEY passkeys_user (user_id),
    CONSTRAINT passkeys_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Challenges gelten 5 Minuten und nur einmal; gespeichert wird der SHA-256-Hash.
CREATE TABLE passkey_challenges (
    id             BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    challenge_hash CHAR(64) CHARACTER SET ascii NOT NULL,
    purpose        VARCHAR(16) NOT NULL,
    user_id        BIGINT UNSIGNED NULL,
    link_id        BIGINT UNSIGNED NULL,
    expires_at     DATETIME(3) NOT NULL,
    UNIQUE KEY passkey_challenges_hash (challenge_hash),
    KEY passkey_challenges_expires (expires_at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
