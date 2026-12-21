-- A signup through a form with a tag is a signup for the newsletter (HITL 20.12.). Whoever entered a tag through a
-- form, confirmed it (or signed up without a confirmation mail) and was only noted ('ohne') until now becomes a
-- subscriber: the consent of that entry covers the newsletter. Nobody who is unsubscribed, cleaned or still waiting
-- for a confirmation is touched, nor anybody a staff member noted, nor anybody who took the entry back.
CREATE TEMPORARY TABLE tag_signup_subscribers AS
SELECT c.id AS contact_id, e.id AS entry_id
FROM contacts c
JOIN (SELECT a.contact_id, MAX(a.id) AS id
      FROM tag_anmeldungen a
      JOIN contact_tags ct ON ct.contact_id = a.contact_id AND ct.tag_id = a.tag_id
      WHERE a.einwilligung_version <> 'staff' AND a.widerrufen_at IS NULL
        AND (a.confirmed_at IS NOT NULL OR a.ohne_bestaetigung = 1)
      GROUP BY a.contact_id) l ON l.contact_id = c.id
JOIN tag_anmeldungen e ON e.id = l.id
WHERE c.status = 'ohne';

UPDATE contacts c
JOIN tag_signup_subscribers s ON s.contact_id = c.id
JOIN tag_anmeldungen e ON e.id = s.entry_id
SET c.status = 'subscribed', c.ohne_bestaetigung = (e.confirmed_at IS NULL), c.confirmed_at = e.confirmed_at,
    c.confirm_ip = e.confirm_ip, c.signup_at = COALESCE(c.signup_at, e.signup_at), c.unsubscribed_at = NULL,
    c.unsubscribe_token = COALESCE(c.unsubscribe_token,
        REPLACE(REPLACE(REPLACE(TO_BASE64(RANDOM_BYTES(32)), '+', '-'), '/', '_'), '=', ''));

-- The subscription of the standard newsletter (the one a person is counted in), also where there are several.
INSERT INTO abos (contact_id, newsletter_id, status, source, consent_text_version, signup_at, signup_ip,
                  confirmed_at, confirm_ip, unsubscribed_at, unsubscribe_token, created_at, ohne_bestaetigung)
SELECT c.id, n.id, c.status, c.source, c.consent_text_version, c.signup_at, c.signup_ip, c.confirmed_at, c.confirm_ip,
       c.unsubscribed_at, c.unsubscribe_token, c.created_at, c.ohne_bestaetigung
FROM contacts c
JOIN tag_signup_subscribers s ON s.contact_id = c.id
JOIN newsletters n ON n.mandant_id = c.mandant_id AND n.standard = 1
ON DUPLICATE KEY UPDATE status = VALUES(status), source = VALUES(source),
    consent_text_version = VALUES(consent_text_version), signup_at = VALUES(signup_at), signup_ip = VALUES(signup_ip),
    confirmed_at = VALUES(confirmed_at), confirm_ip = VALUES(confirm_ip), unsubscribed_at = VALUES(unsubscribed_at),
    unsubscribe_token = VALUES(unsubscribe_token), ohne_bestaetigung = VALUES(ohne_bestaetigung);

DROP TEMPORARY TABLE tag_signup_subscribers;
