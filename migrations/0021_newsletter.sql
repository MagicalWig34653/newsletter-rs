-- Mehrere Newsletter je Kunde (Konzept docs/konzept/mehrfach-newsletter.md, Abschnitte 2 und 3), Stufe B.
-- Nur Hinzufügen (expand): alte Spalten und Tabellen bleiben, das vorige Abbild läuft weiter. „Newsletter 1“ je
-- Kunde und das Kopieren von contacts nach abos erledigt `newsletter::abgleichen` direkt nach der Migration
-- (unter derselben Sperre, auch nach einem Rückweg), damit es nur eine Fassung dieser Logik gibt.
CREATE TABLE newsletters (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,
  kennung VARCHAR(40) NOT NULL,
  name VARCHAR(200) NOT NULL,
  beschreibung VARCHAR(500) NULL,
  oeffentlich TINYINT(1) NOT NULL DEFAULT 1,
  -- 1 beim Standard-Newsletter, sonst NULL: der eindeutige Schlüssel erzwingt höchstens einen je Kunde.
  standard TINYINT UNSIGNED NULL,
  akzentfarbe VARCHAR(9) NULL,
  ueberschrift VARCHAR(200) NULL,
  einleitung VARCHAR(500) NULL,
  knopf VARCHAR(60) NULL,
  thema VARCHAR(200) NULL,
  einwilligung_version VARCHAR(64) NULL,
  rueckmeldung_an VARCHAR(1000) NULL,
  pruefadressen VARCHAR(1000) NULL,
  website_schluessel VARCHAR(1000) NULL,
  turnstile_secret VARCHAR(1000) NULL,
  mailserver_id BIGINT UNSIGNED NULL,
  absender_name VARCHAR(200) NULL,
  antwort_an VARCHAR(254) NULL,
  archiviert_am DATETIME(3) NULL,
  env_uebernommen DATETIME(3) NULL,
  created_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
  CONSTRAINT newsletters_standard CHECK (standard IS NULL OR standard = 1),
  UNIQUE KEY newsletters_kennung (mandant_id, kennung),
  UNIQUE KEY newsletters_ein_standard (mandant_id, standard),
  CONSTRAINT newsletters_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id),
  CONSTRAINT newsletters_mailserver FOREIGN KEY (mailserver_id) REFERENCES mailserver (id) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Person ↔ Newsletter. „bereinigt“ bleibt an der Person (contacts.status) und steht hier als abgemeldet.
CREATE TABLE abos (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  contact_id BIGINT UNSIGNED NOT NULL,
  newsletter_id BIGINT UNSIGNED NOT NULL,
  status VARCHAR(16) NOT NULL DEFAULT 'pending',
  source VARCHAR(64) NOT NULL DEFAULT '',
  consent_text_version VARCHAR(64) NULL,
  signup_at DATETIME(3) NULL,
  signup_ip VARCHAR(45) NULL,
  confirmed_at DATETIME(3) NULL,
  confirm_ip VARCHAR(45) NULL,
  unsubscribed_at DATETIME(3) NULL,
  confirm_token CHAR(43) CHARACTER SET ascii COLLATE ascii_bin NULL,
  confirm_expires_at DATETIME(3) NULL,
  unsubscribe_token CHAR(43) CHARACTER SET ascii COLLATE ascii_bin NULL,
  request_at DATETIME(3) NULL,
  request_ip VARCHAR(45) NULL,
  request_source VARCHAR(64) NULL,
  request_consent_version VARCHAR(64) NULL,
  created_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
  CONSTRAINT abos_status CHECK (status IN ('pending', 'subscribed', 'unsubscribed')),
  UNIQUE KEY abos_person_newsletter (contact_id, newsletter_id),
  UNIQUE KEY abos_confirm_token (confirm_token),
  UNIQUE KEY abos_unsubscribe_token (unsubscribe_token),
  KEY abos_newsletter (newsletter_id, status),
  CONSTRAINT abos_contact FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE,
  CONSTRAINT abos_newsletter FOREIGN KEY (newsletter_id) REFERENCES newsletters (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Ausgaben gehören zu einem Newsletter (NULL nur, wenn das vorige Abbild sie angelegt hat; der Abgleich füllt es).
ALTER TABLE campaigns
  ADD COLUMN newsletter_id BIGINT UNSIGNED NULL,
  ADD CONSTRAINT campaigns_newsletter FOREIGN KEY (newsletter_id) REFERENCES newsletters (id);

-- Rechte je Newsletter: Gruppen gelten für alle Newsletter (Vorgabe) oder für eine Auswahl.
ALTER TABLE user_groups ADD COLUMN alle_newsletter TINYINT(1) NOT NULL DEFAULT 1;
CREATE TABLE gruppe_newsletter (
  group_id BIGINT UNSIGNED NOT NULL,
  newsletter_id BIGINT UNSIGNED NOT NULL,
  PRIMARY KEY (group_id, newsletter_id),
  CONSTRAINT gruppe_newsletter_gruppe FOREIGN KEY (group_id) REFERENCES user_groups (id) ON DELETE CASCADE,
  CONSTRAINT gruppe_newsletter_newsletter FOREIGN KEY (newsletter_id) REFERENCES newsletters (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
