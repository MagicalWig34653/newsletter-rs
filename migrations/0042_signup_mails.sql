-- Card DD603CB1: confirmation and welcome mails editable per newsletter and per tag. One row per newsletter or tag
-- and kind. The live columns are what readers get (NULL: the program's default); the draft columns hold a change
-- that still needs a test mail and "publish". Only adds; `tags.mail_betreff` and `tags.mail_text` stay for the way
-- back to the previous image, the program no longer reads them.
CREATE TABLE signup_mails (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,
  -- "newsletter:<id>:<kind>" or "tag:<id>:<kind>"; one row per mail.
  scope_key VARCHAR(80) NOT NULL,
  newsletter_id BIGINT UNSIGNED NULL,
  tag_id BIGINT UNSIGNED NULL,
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
  UNIQUE KEY signup_mails_scope (scope_key),
  KEY signup_mails_mandant (mandant_id),
  CONSTRAINT signup_mails_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id),
  CONSTRAINT signup_mails_newsletter FOREIGN KEY (newsletter_id) REFERENCES newsletters (id) ON DELETE CASCADE,
  CONSTRAINT signup_mails_tag FOREIGN KEY (tag_id) REFERENCES tags (id) ON DELETE CASCADE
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

-- Texts already written at a tag become its published mail, word for word. The links used to follow the text;
-- now the confirmation link is a placeholder in the text and "Austragen" sits in the fixed footer.
INSERT INTO signup_mails (mandant_id, scope_key, tag_id, kind, subject, body_text, published_at, published_by)
SELECT t.mandant_id, CONCAT('tag:', t.id, ':confirm'), t.id, 'confirm',
       REPLACE(COALESCE(NULLIF(t.mail_betreff, ''), 'Bitte bestätigen: {{tag}}'), '{{kunde}}', '{{customer}}'),
       CONCAT(REPLACE(COALESCE(NULLIF(t.mail_text, ''),
                               'Bitte bestätigen Sie Ihren Eintrag „{{tag}}“. Wenn Sie das nicht waren, müssen Sie nichts tun.'),
                      '{{kunde}}', '{{customer}}'),
              '\n\nBestätigen:\n{{confirm_link}}'),
       CURRENT_TIMESTAMP(3), 'Übernahme aus dem Tag'
FROM tags t
WHERE COALESCE(t.mail_betreff, '') <> '' OR COALESCE(t.mail_text, '') <> '';
