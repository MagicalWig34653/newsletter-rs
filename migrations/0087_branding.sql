-- Branding per newsletter: a second logo for dark backgrounds and the font of pages and mails. NULL keeps the look
-- of before (same logo everywhere, sans-serif).
ALTER TABLE mandanten
  ADD COLUMN logo_dark_media_id BIGINT UNSIGNED NULL,
  ADD CONSTRAINT mandanten_logo_dark_media_fk FOREIGN KEY (logo_dark_media_id) REFERENCES media (id) ON DELETE SET NULL,
  ADD COLUMN font VARCHAR(10) NULL;

-- Look of the administration, one row for the whole installation; without it the program's own name and marks.
CREATE TABLE admin_branding (
  id TINYINT UNSIGNED NOT NULL PRIMARY KEY CHECK (id = 1),
  name VARCHAR(40) NULL,
  color CHAR(7) NULL,
  logo_mime VARCHAR(20) NULL,
  logo MEDIUMBLOB NULL,
  symbol_mime VARCHAR(20) NULL,
  symbol MEDIUMBLOB NULL
);
