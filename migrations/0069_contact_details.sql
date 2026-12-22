-- Contact details per newsletter (card 055890AC): shown in the footer of system mails and reader pages. All
-- optional. Expand only: the previous image ignores the columns.
ALTER TABLE mandanten
  ADD COLUMN contact_name VARCHAR(200) NULL,
  ADD COLUMN contact_street VARCHAR(200) NULL,
  ADD COLUMN contact_city VARCHAR(200) NULL,
  ADD COLUMN contact_phone VARCHAR(40) NULL,
  ADD COLUMN contact_email VARCHAR(254) NULL,
  ADD COLUMN contact_website VARCHAR(500) NULL;
