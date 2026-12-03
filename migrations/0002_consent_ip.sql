-- Einwilligungsnachweis: IP-Adresse des Aufrufers bei Anmeldung und Bestätigung (IPv6 bis 45 Zeichen).
ALTER TABLE contacts
    ADD COLUMN signup_ip  VARCHAR(45) NULL AFTER signup_at,
    ADD COLUMN confirm_ip VARCHAR(45) NULL AFTER confirmed_at;
