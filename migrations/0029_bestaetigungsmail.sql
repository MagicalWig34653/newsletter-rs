-- Karte 07198739: Bestätigungs-Mail je Anmeldeformular abschaltbar (Vorgabe an). Nur Hinzufügen mit Vorgaben: das
-- vorige Abbild läuft nach einem Rückweg unverändert weiter. `ohne_bestaetigung` gehört zum Einwilligungsnachweis.
ALTER TABLE newsletters ADD COLUMN bestaetigungsmail TINYINT(1) NOT NULL DEFAULT 1;
ALTER TABLE tags ADD COLUMN bestaetigungsmail TINYINT(1) NOT NULL DEFAULT 1;
ALTER TABLE contacts ADD COLUMN ohne_bestaetigung TINYINT(1) NOT NULL DEFAULT 0;
ALTER TABLE abos ADD COLUMN ohne_bestaetigung TINYINT(1) NOT NULL DEFAULT 0;
ALTER TABLE tag_anmeldungen ADD COLUMN ohne_bestaetigung TINYINT(1) NOT NULL DEFAULT 0;
