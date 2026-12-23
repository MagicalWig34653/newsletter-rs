-- Card 4E74AE45: whether the status line of the signup protection shows, for the newsletter and per place it is
-- embedded (NULL: the newsletter's value). Additive only: the previous image keeps running after a rollback.
ALTER TABLE signup_guard_settings
  ADD COLUMN status_line_visible TINYINT(1) NOT NULL DEFAULT 0,
  ADD COLUMN signup_page_status_line TINYINT(1) NULL;
ALTER TABLE optin_ways ADD COLUMN status_line_visible TINYINT(1) NULL;
