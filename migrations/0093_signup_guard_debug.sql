-- Card 77D0D146: the console output of the signup protection, a switch of the newsletter, off unless set.
-- Adding only: an older version ignores the column.
ALTER TABLE signup_guard_settings ADD COLUMN debug_console BOOLEAN NOT NULL DEFAULT FALSE;
