-- Einstellungen, die die Verwaltung ändert (zuerst der Absendername). Ein Eintrag überschreibt den Standard aus
-- der Konfiguration (NEWSLETTER_SENDER_NAME); ohne Eintrag gilt der Standard.
CREATE TABLE settings (
    name VARCHAR(64) NOT NULL PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Neues Recht: Gruppen, die Benutzer verwalten dürfen, dürfen auch den Absender ändern.
INSERT INTO user_group_rights (group_id, `right`)
SELECT group_id, 'einstellungen.aendern' FROM user_group_rights WHERE `right` = 'benutzer.verwalten';
