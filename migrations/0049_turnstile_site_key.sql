-- Website key of Cloudflare Turnstile for the hosted sign-up page (needed while the confirmation mail is off).
-- Additive: the previous image ignores the column.
ALTER TABLE mandanten
    ADD COLUMN turnstile_site_key VARCHAR(100) NULL;
