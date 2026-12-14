-- Verwalter-Oberfläche und Remote-MCP: Benutzer, Gruppen, Rechte, Sitzungen, Passwort-Reset und Protokoll
-- (Konzept 2.3). Rechte sind eine feste Liste im Programm; hier steht nur, welche Gruppe welches Recht hat.
CREATE TABLE users (
    id            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    email         VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,
    email_norm    VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin AS (LOWER(email)) STORED,
    name          VARCHAR(100) NOT NULL,
    -- Argon2id (PHC-Zeichenkette); NULL bis der Benutzer sein Passwort über den Link selbst setzt.
    password_hash VARCHAR(255) NULL,
    created_by    BIGINT UNSIGNED NULL,
    created_at    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    last_login_at DATETIME(3) NULL,
    disabled_at   DATETIME(3) NULL,
    UNIQUE KEY users_email (email_norm),
    CONSTRAINT users_created_by FOREIGN KEY (created_by) REFERENCES users (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE user_groups (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    name        VARCHAR(64) NOT NULL,
    description VARCHAR(255) NOT NULL DEFAULT '',
    UNIQUE KEY user_groups_name (name)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE user_group_members (
    user_id  BIGINT UNSIGNED NOT NULL,
    group_id BIGINT UNSIGNED NOT NULL,
    PRIMARY KEY (user_id, group_id),
    CONSTRAINT ugm_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    CONSTRAINT ugm_group FOREIGN KEY (group_id) REFERENCES user_groups (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE user_group_rights (
    group_id BIGINT UNSIGNED NOT NULL,
    `right`  VARCHAR(64) NOT NULL,
    PRIMARY KEY (group_id, `right`),
    CONSTRAINT ugr_group FOREIGN KEY (group_id) REFERENCES user_groups (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Einmalige Links für Passwort-Reset und erste Passwortvergabe; gespeichert wird nur der SHA-256-Hash.
CREATE TABLE password_resets (
    id           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id      BIGINT UNSIGNED NOT NULL,
    token_hash   CHAR(64) CHARACTER SET ascii NOT NULL,
    expires_at   DATETIME(3) NOT NULL,
    used_at      DATETIME(3) NULL,
    requested_ip VARCHAR(45) NULL,
    UNIQUE KEY password_resets_token (token_hash),
    CONSTRAINT pr_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Browser-Sitzungen der Verwalter-Oberfläche (Cookie HttpOnly, SameSite=Strict); nur der Hash des Tokens.
CREATE TABLE sessions (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id     BIGINT UNSIGNED NOT NULL,
    token_hash  CHAR(64) CHARACTER SET ascii NOT NULL,
    csrf        CHAR(43) CHARACTER SET ascii NOT NULL,
    created_at  DATETIME(3) NOT NULL,
    last_seen   DATETIME(3) NOT NULL,
    expires_at  DATETIME(3) NOT NULL,
    ip          VARCHAR(45) NULL,
    UNIQUE KEY sessions_token (token_hash),
    CONSTRAINT sessions_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Protokoll: wer hat wann was geändert. `details` ohne Adressen.
CREATE TABLE audit_log (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    at          DATETIME(3) NOT NULL,
    user_id     BIGINT UNSIGNED NULL,
    actor       VARCHAR(16) NOT NULL,
    action      VARCHAR(64) NOT NULL,
    object_type VARCHAR(32) NOT NULL DEFAULT '',
    object_id   BIGINT UNSIGNED NULL,
    details     VARCHAR(1000) NOT NULL DEFAULT '',
    KEY audit_at (at),
    KEY audit_object (object_type, object_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Gruppen zum Start (Entscheidung 9, Vorschlag als Standard).
INSERT INTO user_groups (name, description) VALUES
    ('Verwaltung', 'Alles: Empfänger, Versände, Import, Benutzer, Gruppen, Einstellungen'),
    ('Adresspflege', 'Empfänger ansehen, anlegen, ändern und abmelden');

INSERT INTO user_group_rights (group_id, `right`)
SELECT g.id, r.r FROM user_groups g
JOIN (SELECT 'kontakte.lesen' r UNION ALL SELECT 'kontakte.anlegen' UNION ALL SELECT 'kontakte.aendern'
      UNION ALL SELECT 'kontakte.abmelden' UNION ALL SELECT 'kontakte.export' UNION ALL SELECT 'versand.lesen'
      UNION ALL SELECT 'versand.bearbeiten' UNION ALL SELECT 'versand.freigeben' UNION ALL SELECT 'import.ausfuehren'
      UNION ALL SELECT 'benutzer.verwalten' UNION ALL SELECT 'gruppen.verwalten' UNION ALL SELECT 'einstellungen.lesen'
      UNION ALL SELECT 'assistent.lesen' UNION ALL SELECT 'assistent.versenden') r
WHERE g.name = 'Verwaltung';

INSERT INTO user_group_rights (group_id, `right`)
SELECT g.id, r.r FROM user_groups g
JOIN (SELECT 'kontakte.lesen' r UNION ALL SELECT 'kontakte.anlegen' UNION ALL SELECT 'kontakte.aendern'
      UNION ALL SELECT 'kontakte.abmelden') r
WHERE g.name = 'Adresspflege';
