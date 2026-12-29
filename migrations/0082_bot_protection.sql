-- Card 93BCF6BA: every form has exactly one protection against bots; sensitivity and exempt addresses of the
-- built-in one. Additive only: the old switch `turnstile` stays and is kept in step, so the previous image keeps
-- running after a rollback.
ALTER TABLE optin_ways
  ADD COLUMN bot_protection VARCHAR(10) CHARACTER SET ascii NOT NULL DEFAULT 'none' AFTER turnstile;

-- JSON per way (empty: the normal level) and one address or network per line.
ALTER TABLE signup_guard_settings
  ADD COLUMN sensitivity VARCHAR(2000) NOT NULL DEFAULT '',
  ADD COLUMN exempt_ips VARCHAR(2000) NOT NULL DEFAULT '';

UPDATE optin_ways SET bot_protection = 'turnstile' WHERE turnstile = 1;

-- The former switch for all forms replaced Turnstile, so it wins.
UPDATE optin_ways w JOIN signup_guard_settings s ON s.mandant_id = w.mandant_id
   SET w.bot_protection = 'torwache', w.turnstile = 0
 WHERE s.enabled = 1 AND s.forms_on = 1;
