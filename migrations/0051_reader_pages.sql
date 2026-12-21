-- Card 336C5489 ("Mails an Leser"): the system mail "Neuer Abmelde-Link" and the four confirmation pages are further
-- kinds of `signup_mails` (no second table). Mails and pages built in the editor keep their blocks next to the HTML;
-- a page has blocks only. Adding only: an older version reads subject, text and HTML and ignores the new kinds.
ALTER TABLE signup_mails
    ADD COLUMN blocks LONGTEXT NULL,
    ADD COLUMN draft_blocks LONGTEXT NULL;
ALTER TABLE signup_mail_versions
    ADD COLUMN blocks LONGTEXT NULL;
