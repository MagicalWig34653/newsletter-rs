-- Neue Adresse eines angemeldeten Empfängers, solange sie nicht bestätigt ist. Bis dahin gilt `email`.
-- Nur ergänzend: Das vorige Abbild kennt die Spalte nicht und nimmt solche Links nicht an.
ALTER TABLE contacts
    ADD COLUMN request_email VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NULL;
