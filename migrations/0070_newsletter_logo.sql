-- Logo per newsletter (card 055890AC): a medium shown in the system mails and reader pages. Expand only; deleting
-- the medium (after the question) removes the logo.
ALTER TABLE mandanten
  ADD COLUMN logo_media_id BIGINT UNSIGNED NULL,
  ADD CONSTRAINT mandanten_logo_media_fk FOREIGN KEY (logo_media_id) REFERENCES media (id) ON DELETE SET NULL;
