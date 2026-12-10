-- Mandanten Stufe 2: mehrere Kunden in einer Verwaltung. Alles Neue ist leer erlaubt oder vorbelegt, damit das
-- Abbild der Stufe 1 auf diesem Schema weiterläuft (Rückweg). 0015 bis 0019 bleiben frei für parallele Arbeit.

ALTER TABLE mandanten
  ADD COLUMN kennung VARCHAR(40) NULL,
  ADD COLUMN akzentfarbe VARCHAR(9) NULL,
  ADD COLUMN ueberschrift VARCHAR(200) NULL,
  ADD COLUMN einleitung VARCHAR(500) NULL,
  ADD COLUMN knopf VARCHAR(60) NULL,
  ADD COLUMN thema VARCHAR(200) NULL,
  ADD COLUMN rueckmeldung_an VARCHAR(1000) NULL,
  ADD COLUMN pruefadressen VARCHAR(1000) NULL,
  ADD COLUMN website_schluessel VARCHAR(1000) NULL,
  ADD COLUMN turnstile_secret VARCHAR(1000) NULL,
  ADD COLUMN website_uebernommen DATETIME(3) NULL,
  ADD UNIQUE KEY mandanten_kennung (kennung);

ALTER TABLE users ADD COLUMN superadmin TINYINT(1) NOT NULL DEFAULT 0;

-- Der erste Verwalter aus der Einrichtung wird Superadmin.
UPDATE users SET superadmin = 1 WHERE id = (
  SELECT id FROM (
    SELECT MIN(u.id) AS id FROM users u
    JOIN user_group_members m ON m.user_id = u.id
    JOIN user_group_rights r ON r.group_id = m.group_id
    WHERE u.disabled_at IS NULL AND r.`right` = 'benutzer.verwalten'
  ) erster
);

CREATE TABLE mandant_mitglieder (
  mandant_id BIGINT UNSIGNED NOT NULL,
  user_id BIGINT UNSIGNED NOT NULL,
  PRIMARY KEY (mandant_id, user_id),
  CONSTRAINT mitglieder_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id),
  CONSTRAINT mitglieder_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

INSERT INTO mandant_mitglieder (mandant_id, user_id) SELECT 1, id FROM users;

INSERT IGNORE INTO user_group_rights (group_id, `right`)
  SELECT group_id, 'kunde.verwalten' FROM user_group_rights WHERE `right` = 'mailserver.verwalten';
