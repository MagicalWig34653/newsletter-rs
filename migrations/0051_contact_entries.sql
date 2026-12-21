-- Card 2C527233: every entry of an address is kept with its way (form, signup page, import, by hand). A second form
-- for an address that is already signed up stays visible as history. Only additive; nothing is read from it by the
-- send path.
CREATE TABLE contact_entries (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,
  contact_id BIGINT UNSIGNED NULL,
  email_norm VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,
  way VARCHAR(16) NOT NULL,                 -- 'form', 'signup', 'import' or 'staff'
  label VARCHAR(190) NOT NULL DEFAULT '',   -- form name or source text at the time of the entry
  form_id BIGINT UNSIGNED NULL,
  tag_name VARCHAR(100) NULL,               -- set when the entry also asked for a tag
  entered_at DATETIME(3) NOT NULL,
  KEY contact_entries_contact (contact_id),
  KEY contact_entries_email (mandant_id, email_norm),
  CONSTRAINT contact_entries_contact FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Entries that happened before this table: the first sign-up of every address, as far as it is known.
INSERT INTO contact_entries (mandant_id, contact_id, email_norm, way, label, form_id, entered_at)
SELECT c.mandant_id, c.id, LOWER(c.email),
       CASE WHEN w.id IS NOT NULL THEN 'form'
            WHEN c.source = 'mitarbeiter' THEN 'staff'
            WHEN c.source = 'mailchimp-import' THEN 'import'
            ELSE 'signup' END,
       COALESCE(w.name, CASE WHEN c.source IN ('mitarbeiter', 'mailchimp-import', 'website') THEN '' ELSE c.source END),
       w.id, c.signup_at
FROM contacts c
LEFT JOIN optin_ways w ON w.mandant_id = c.mandant_id AND c.consent_text_version = CONCAT('weg-', w.public_id)
WHERE c.status <> 'ohne' AND c.signup_at IS NOT NULL;
