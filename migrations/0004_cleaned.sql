-- Status 'cleaned': dauerhaft unzustellbar (z. B. aus einem Import). Wie 'unsubscribed' bekommt ein
-- solcher Kontakt nie eine Mail; meldet er sich selbst neu an, läuft das normale Double-Opt-in.
ALTER TABLE contacts DROP CONSTRAINT contacts_status;
ALTER TABLE contacts
    ADD CONSTRAINT contacts_status CHECK (status IN ('pending', 'subscribed', 'unsubscribed', 'cleaned'));
