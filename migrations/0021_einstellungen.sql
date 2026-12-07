-- Einstellungen in der Verwaltung statt in der Umgebung (Karte 322ED949). Alles leer erlaubt oder vorbelegt, damit
-- das vorige Abbild auf diesem Schema weiterläuft (Rückweg). Leer heißt: Vorgabe des Programms.
-- takt_ms gilt für den ganzen Server und steht nur beim ersten Kunden.
-- uebernommen: Spalten, die schon aus der Umgebung übernommen oder in der Verwaltung gespeichert wurden; für sie
-- gilt die Umgebung nie wieder.

ALTER TABLE mandanten
  ADD COLUMN einwilligung_version VARCHAR(64) NULL,
  ADD COLUMN versuche INT UNSIGNED NULL,
  ADD COLUMN foto_quellen VARCHAR(1000) NULL,
  ADD COLUMN assistent TINYINT(1) NULL,
  ADD COLUMN takt_ms INT UNSIGNED NULL,
  ADD COLUMN uebernommen VARCHAR(500) NOT NULL DEFAULT '';
