-- Card DD603CB1: confirmation and welcome mail editable per newsletter. One row per newsletter and kind. The live
-- columns are what readers get (NULL: the program's default); the draft columns hold a change that still needs a
-- test mail and "publish". Tags have no own texts any more (Lino 20.12., question 8): `tags.mail_betreff` and
-- `tags.mail_text` stay untouched for the way back to the previous image, the program no longer reads them.
CREATE TABLE signup_mails (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,
  newsletter_id BIGINT UNSIGNED NOT NULL,
  -- "confirm" or "welcome"
  kind VARCHAR(20) NOT NULL,
  -- Only the welcome mail can be switched off.
  enabled BOOLEAN NOT NULL DEFAULT TRUE,
  subject VARCHAR(200) NULL,
  body_text TEXT NULL,
  body_html MEDIUMTEXT NULL,
  published_at DATETIME(3) NULL,
  published_by VARCHAR(255) NULL,
  draft_subject VARCHAR(200) NULL,
  draft_text TEXT NULL,
  draft_html MEDIUMTEXT NULL,
  draft_saved_at DATETIME(3) NULL,
  draft_saved_by VARCHAR(255) NULL,
  draft_tested_at DATETIME(3) NULL,
  UNIQUE KEY signup_mails_mail (newsletter_id, kind),
  KEY signup_mails_mandant (mandant_id),
  CONSTRAINT signup_mails_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id),
  CONSTRAINT signup_mails_newsletter FOREIGN KEY (newsletter_id) REFERENCES newsletters (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Earlier published versions, newest first; "back to default" and "publish" keep the previous text here.
CREATE TABLE signup_mail_versions (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  signup_mail_id BIGINT UNSIGNED NOT NULL,
  subject VARCHAR(200) NOT NULL,
  body_text TEXT NOT NULL,
  body_html MEDIUMTEXT NULL,
  published_at DATETIME(3) NULL,
  published_by VARCHAR(255) NULL,
  replaced_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
  KEY signup_mail_versions_mail (signup_mail_id, replaced_at),
  CONSTRAINT signup_mail_versions_mail FOREIGN KEY (signup_mail_id) REFERENCES signup_mails (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
