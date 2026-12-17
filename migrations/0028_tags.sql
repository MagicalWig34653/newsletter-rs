-- Tags und Interessentenliste (Karte 1214D1B3, Konzept docs/konzept-interessentenliste.md §2). Nur Hinzufügen:
-- das vorige Abbild läuft nach einem Rückweg unverändert weiter.
CREATE TABLE tags (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,
  kennung VARCHAR(40) NOT NULL,
  name VARCHAR(100) NOT NULL,
  mail_betreff VARCHAR(200) NULL,
  mail_text VARCHAR(2000) NULL,
  created_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
  UNIQUE KEY tags_kennung (mandant_id, kennung),
  UNIQUE KEY tags_name (mandant_id, name),
  CONSTRAINT tags_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE contact_tags (
  contact_id BIGINT UNSIGNED NOT NULL,
  tag_id BIGINT UNSIGNED NOT NULL,
  seit DATETIME(3) NOT NULL,
  herkunft VARCHAR(16) NOT NULL,                 -- 'formular' | 'verwaltung' | 'assistent'
  PRIMARY KEY (contact_id, tag_id),
  KEY contact_tags_tag (tag_id),
  CONSTRAINT contact_tags_contact FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE,
  CONSTRAINT contact_tags_tag FOREIGN KEY (tag_id) REFERENCES tags (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Offene Anfragen und Einwilligungsprotokoll.
CREATE TABLE tag_anmeldungen (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,
  tag_id BIGINT UNSIGNED NULL,
  tag_name VARCHAR(100) NOT NULL,
  contact_id BIGINT UNSIGNED NULL,
  email VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,
  email_norm VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin AS (LOWER(email)) STORED,
  offen TINYINT NULL,                            -- 1 bis zur Bestätigung, dann NULL
  token CHAR(43) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  einwilligung_version VARCHAR(64) NOT NULL,     -- vom Aufrufer
  einwilligung_text VARCHAR(1000) NULL,          -- vom Aufrufer, falls mitgeschickt
  quelle VARCHAR(64) NOT NULL,
  signup_at DATETIME(3) NOT NULL,
  signup_ip VARCHAR(45) NULL,
  expires_at DATETIME(3) NOT NULL,
  confirmed_at DATETIME(3) NULL,
  confirm_ip VARCHAR(45) NULL,
  widerrufen_at DATETIME(3) NULL,
  UNIQUE KEY tag_anmeldungen_token (token),
  UNIQUE KEY tag_anmeldungen_offen (tag_id, email_norm, offen),
  KEY tag_anmeldungen_email (mandant_id, email_norm),
  CONSTRAINT tag_anmeldungen_tag FOREIGN KEY (tag_id) REFERENCES tags (id) ON DELETE SET NULL,
  CONSTRAINT tag_anmeldungen_contact FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Status 'ohne': nur vorgemerkt, kein Newsletter. `abos` spiegelt jeden Kontakt, muss ihn also auch zulassen.
ALTER TABLE contacts DROP CONSTRAINT contacts_status;
ALTER TABLE contacts
    ADD CONSTRAINT contacts_status CHECK (status IN ('pending', 'subscribed', 'unsubscribed', 'cleaned', 'ohne'));
ALTER TABLE abos DROP CONSTRAINT abos_status;
ALTER TABLE abos
    ADD CONSTRAINT abos_status CHECK (status IN ('pending', 'subscribed', 'unsubscribed', 'ohne'));
