-- The audit log names recipients by number, never by address: entries written before get the same form. Reports keep
-- their numbers, without texts about recipients who are gone. Only data changes, the previous image keeps running.

-- "how: Tag „Kurs“, address": the address is the last part.
UPDATE audit_log
SET details = LEFT(details, CHAR_LENGTH(details) - CHAR_LENGTH(SUBSTRING_INDEX(details, ', ', -1)) - 2)
WHERE object_type = 'contact' AND details LIKE '%, %@%'
  AND SUBSTRING_INDEX(details, ', ', -1) REGEXP '^[^ ,;<>()„“]+@[^ ,;<>()„“]+$';

-- Anywhere else in the entry of a recipient.
UPDATE audit_log
SET details = REGEXP_REPLACE(details, '[^ ,;<>()„“]+@[^ ,;<>()„“]+', '(Adresse entfernt)')
WHERE object_type = 'contact' AND details LIKE '%@%';

UPDATE deliveries
SET last_error = NULL, bounce_detail = NULL, tracking_id = NULL
WHERE contact_id IS NULL AND status NOT IN ('pending', 'sending')
  AND (last_error IS NOT NULL OR bounce_detail IS NOT NULL OR tracking_id IS NOT NULL);
