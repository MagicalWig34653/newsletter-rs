-- Kontakte mit Status, Herkunft und Einwilligungsnachweis sowie Tokens für Bestätigung und Abmeldung.
CREATE TABLE contacts (
    id                   BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    email                VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,
    -- Vergleich ohne Groß-/Kleinschreibung, aber sonst exakt (keine Akzent-Gleichsetzung).
    email_norm           VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin AS (LOWER(email)) STORED,
    status               VARCHAR(16) NOT NULL DEFAULT 'pending',
    source               VARCHAR(64) NOT NULL DEFAULT '',
    consent_text_version VARCHAR(64) NULL,
    signup_at            DATETIME(3) NULL,
    confirmed_at         DATETIME(3) NULL,
    unsubscribed_at      DATETIME(3) NULL,
    confirm_token        CHAR(43) CHARACTER SET ascii COLLATE ascii_bin NULL,
    confirm_expires_at   DATETIME(3) NULL,
    unsubscribe_token    CHAR(43) CHARACTER SET ascii COLLATE ascii_bin NULL,
    created_at           DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    CONSTRAINT contacts_status CHECK (status IN ('pending', 'subscribed', 'unsubscribed')),
    UNIQUE KEY contacts_email (email_norm),
    UNIQUE KEY contacts_confirm_token (confirm_token),
    UNIQUE KEY contacts_unsubscribe_token (unsubscribe_token)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
