-- Card 934BA115: what the confirmation mail said belongs to the proof of consent. The secret of its links is left out.
-- Only additions, so the previous image keeps running.

ALTER TABLE confirmation_mails
    ADD COLUMN subject   VARCHAR(500) NULL,
    ADD COLUMN mail_text MEDIUMTEXT NULL;
