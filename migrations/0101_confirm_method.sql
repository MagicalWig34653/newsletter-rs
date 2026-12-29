-- How a subscription or tag request was confirmed: 'check' (bot protection on the confirmation page) or 'button'
-- (card 8C22F95F). `used_confirm_token` keeps the spent link, so that opening it again says "already signed up".
-- Only additions, so the previous image keeps running.
ALTER TABLE abos
    ADD COLUMN confirm_method VARCHAR(8) NULL,
    ADD COLUMN used_confirm_token CHAR(43) CHARACTER SET ascii COLLATE ascii_bin NULL,
    ADD KEY abos_used_confirm_token (used_confirm_token);
ALTER TABLE consent_history ADD COLUMN confirm_method VARCHAR(8) NULL;
ALTER TABLE tag_anmeldungen ADD COLUMN confirm_method VARCHAR(8) NULL;
