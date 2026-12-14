-- .env-Bereinigung (Konzept docs/konzept/mehrfach-newsletter.md, Abschnitt 8): Was nicht vor dem Start feststehen
-- muss, steht in der Datenbank. Nur Hinzufügen (expand): das vorige Abbild läuft weiter.
-- Einstellungen der ganzen Installation (Superadmin): mcp_http, foto_quellen, proxys_zusatz.
CREATE TABLE einstellungen (
  name VARCHAR(64) NOT NULL PRIMARY KEY,
  wert VARCHAR(2000) NOT NULL,
  geaendert_am DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
-- Marker der einmaligen Übernahme der Umgebung in die Angaben des ersten Kunden (Vorgaben für seine Newsletter).
ALTER TABLE mandanten ADD COLUMN angaben_uebernommen DATETIME(3) NULL;
