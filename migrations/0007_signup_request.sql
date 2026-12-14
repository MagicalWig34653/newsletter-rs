-- Offene Anmeldung (Audit F2): Bis zur Bestätigung bleiben Status und Einwilligungsnachweis eines Kontakts
-- unverändert. Die Angaben einer neuen Anmeldung stehen hier und werden erst mit der Bestätigung übernommen.
ALTER TABLE contacts
    ADD COLUMN request_at              DATETIME(3) NULL,
    ADD COLUMN request_ip              VARCHAR(45) NULL,
    ADD COLUMN request_source          VARCHAR(64) NULL,
    ADD COLUMN request_consent_version VARCHAR(64) NULL;
