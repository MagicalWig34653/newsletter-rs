-- Card 7B5355B7: a draft can be built from blocks. `blocks` holds them as JSON (NULL for pasted HTML or text only);
-- `body_html` stays what is sent, built from the blocks by the program. `text_manual` = the text version is the
-- person's own; otherwise the program writes it from the blocks. Adding only: older versions read html and text.
ALTER TABLE campaigns
    ADD COLUMN blocks LONGTEXT NULL,
    ADD COLUMN text_manual BOOLEAN NOT NULL DEFAULT TRUE;
