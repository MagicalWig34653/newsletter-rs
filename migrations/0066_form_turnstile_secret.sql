-- The Turnstile secret key belongs to the form, next to its site key. A secret saved for the customer so far
-- moves to every form that has Turnstile switched on (same encryption key, so the value is copied as it is).
ALTER TABLE optin_ways ADD COLUMN turnstile_secret VARCHAR(1000) NULL AFTER turnstile_site_key;

UPDATE optin_ways w
  JOIN mandanten m ON m.id = w.mandant_id
   SET w.turnstile_secret = m.turnstile_secret
 WHERE w.turnstile = 1 AND m.turnstile_secret IS NOT NULL AND m.turnstile_secret <> '';
