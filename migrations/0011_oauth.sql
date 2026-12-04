-- Anmeldung des Assistenten per OAuth (Remote-MCP unter /mcp). Clients melden sich selbst an (RFC 7591) und
-- bekommen dadurch kein Recht; Rechte entstehen erst, wenn sich ein Benutzer anmeldet und zustimmt.
-- Codes und Tokens stehen nur als SHA-256 in der Datenbank.
CREATE TABLE oauth_clients (
    id            VARCHAR(64) NOT NULL PRIMARY KEY,
    name          VARCHAR(200) NOT NULL,
    redirect_uris TEXT NOT NULL,
    created_at    DATETIME(3) NOT NULL,
    last_used_at  DATETIME(3) NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE oauth_codes (
    code_hash      CHAR(64) NOT NULL PRIMARY KEY,
    client_id      VARCHAR(64) NOT NULL,
    user_id        BIGINT UNSIGNED NOT NULL,
    redirect_uri   VARCHAR(512) NOT NULL,
    code_challenge VARCHAR(128) NOT NULL,
    resource       VARCHAR(512) NOT NULL,
    scope          VARCHAR(255) NOT NULL,
    family_id      CHAR(43) NOT NULL,
    expires_at     DATETIME(3) NOT NULL,
    used_at        DATETIME(3) NULL,
    KEY oauth_codes_expires (expires_at),
    CONSTRAINT oauth_codes_client FOREIGN KEY (client_id) REFERENCES oauth_clients (id) ON DELETE CASCADE,
    CONSTRAINT oauth_codes_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Zugriffs-Token (1 Stunde) und Refresh-Token (30 Tage, bei jeder Erneuerung ersetzt). Alle Tokens einer
-- Anmeldung teilen sich family_id; ein wiederverwendetes Refresh-Token sperrt die ganze Familie.
CREATE TABLE oauth_tokens (
    token_hash CHAR(64) NOT NULL PRIMARY KEY,
    kind       VARCHAR(8) NOT NULL,
    family_id  CHAR(43) NOT NULL,
    client_id  VARCHAR(64) NOT NULL,
    user_id    BIGINT UNSIGNED NOT NULL,
    resource   VARCHAR(512) NOT NULL,
    scope      VARCHAR(255) NOT NULL,
    created_at DATETIME(3) NOT NULL,
    expires_at DATETIME(3) NOT NULL,
    used_at    DATETIME(3) NULL,
    revoked_at DATETIME(3) NULL,
    CONSTRAINT oauth_tokens_kind CHECK (kind IN ('access', 'refresh')),
    KEY oauth_tokens_family (family_id),
    KEY oauth_tokens_user (user_id),
    KEY oauth_tokens_expires (expires_at),
    CONSTRAINT oauth_tokens_client FOREIGN KEY (client_id) REFERENCES oauth_clients (id) ON DELETE CASCADE,
    CONSTRAINT oauth_tokens_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
