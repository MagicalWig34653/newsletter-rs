-- Mandanten und Mailserver (docs/konzept/mandanten.md). Alles hängt ab jetzt an einem Mandanten; vorhandene Zeilen
-- gehören dem Mandanten 1. Stufe 1 arbeitet nur mit Mandant 1 (DEFAULT 1); Stufe 2 setzt die Spalte ausdrücklich.
CREATE TABLE mandanten (
    id              BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    name            VARCHAR(200) NOT NULL,
    created_at      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    -- Zeitpunkt der einmaligen Übernahme von SMTP_* aus der Umgebung; danach gilt nur noch die Verwaltung.
    env_uebernommen DATETIME(3) NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

INSERT INTO mandanten (id, name) VALUES (1, 'Standard');

-- Postausgang und Absender. Das Passwort steht nur verschlüsselt hier (v1:<Kennung>:<Nonce>:<Geheimtext>).
CREATE TABLE mailserver (
    id               BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    mandant_id       BIGINT UNSIGNED NOT NULL DEFAULT 1,
    bezeichnung      VARCHAR(100) NOT NULL,
    host             VARCHAR(253) NOT NULL,
    port             SMALLINT UNSIGNED NOT NULL,
    tls              VARCHAR(16) NOT NULL,
    benutzer         VARCHAR(254) NOT NULL DEFAULT '',
    passwort         VARCHAR(1000) NULL,
    absender_name    VARCHAR(200) NOT NULL,
    absender_adresse VARCHAR(254) NOT NULL,
    antwort_an       VARCHAR(254) NOT NULL DEFAULT '',
    pro_minute       INT UNSIGNED NOT NULL DEFAULT 10,
    pro_stunde       INT UNSIGNED NOT NULL DEFAULT 60,
    pro_tag          INT UNSIGNED NOT NULL DEFAULT 500,
    -- 1 beim Standard-Mailserver, sonst NULL: so erzwingt der eindeutige Schlüssel höchstens einen je Mandant.
    standard         TINYINT UNSIGNED NULL,
    created_at       DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    updated_at       DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    CONSTRAINT mailserver_tls CHECK (tls IN ('required', 'wrapper', 'none')),
    CONSTRAINT mailserver_standard CHECK (standard IS NULL OR standard = 1),
    UNIQUE KEY mailserver_ein_standard (mandant_id, standard),
    CONSTRAINT mailserver_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Kontakte: Adresse eindeutig je Mandant.
ALTER TABLE contacts
    ADD COLUMN mandant_id BIGINT UNSIGNED NOT NULL DEFAULT 1 AFTER id,
    DROP INDEX contacts_email,
    ADD UNIQUE KEY contacts_email (mandant_id, email_norm),
    ADD CONSTRAINT contacts_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id);

-- Newsletter: Mandant und gewählter Mailserver (NULL nur bei fertigen Newslettern, deren Mailserver gelöscht ist).
ALTER TABLE campaigns
    ADD COLUMN mandant_id BIGINT UNSIGNED NOT NULL DEFAULT 1 AFTER id,
    ADD COLUMN mailserver_id BIGINT UNSIGNED NULL AFTER mandant_id,
    ADD CONSTRAINT campaigns_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id),
    ADD CONSTRAINT campaigns_mailserver FOREIGN KEY (mailserver_id) REFERENCES mailserver (id) ON DELETE SET NULL;

-- Gruppen gehören einem Mandanten; wer Mitglied ist, verwaltet diesen Mandanten.
ALTER TABLE user_groups
    ADD COLUMN mandant_id BIGINT UNSIGNED NOT NULL DEFAULT 1 AFTER id,
    DROP INDEX user_groups_name,
    ADD UNIQUE KEY user_groups_name (mandant_id, name),
    ADD CONSTRAINT user_groups_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id);

ALTER TABLE fotos
    ADD COLUMN mandant_id BIGINT UNSIGNED NOT NULL DEFAULT 1 AFTER id,
    ADD CONSTRAINT fotos_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id);

ALTER TABLE audit_log
    ADD COLUMN mandant_id BIGINT UNSIGNED NOT NULL DEFAULT 1 AFTER id,
    ADD CONSTRAINT audit_log_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id);

-- Neues Recht: Mailserver und Absender einrichten; die Gruppe „Verwaltung“ hat bisher alles.
INSERT INTO user_group_rights (group_id, `right`)
SELECT id, 'mailserver.verwalten' FROM user_groups WHERE name = 'Verwaltung';
UPDATE user_groups SET description = 'Alles: Empfänger, Versände, Import, Benutzer, Gruppen, Mailserver, Einstellungen'
WHERE name = 'Verwaltung' AND description = 'Alles: Empfänger, Versände, Import, Benutzer, Gruppen, Einstellungen';
