-- HTML of the sign-up forms (card 656D40E8): one template per newsletter, a form may have its own. Additive: the
-- previous image ignores the tables and columns, and every existing form keeps its fields on the website.
CREATE TABLE form_templates (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  -- Exactly one of the two: the template of a newsletter, or the own HTML of a form.
  mandant_id BIGINT UNSIGNED NULL,
  form_id BIGINT UNSIGNED NULL,
  -- Only for a form: FALSE = it uses the newsletter's template (again), the own HTML stays here.
  in_use BOOLEAN NOT NULL DEFAULT FALSE,
  html MEDIUMTEXT NULL,
  published_at DATETIME(3) NULL,
  published_by VARCHAR(255) NULL,
  -- As typed; checked again before it is shown or published.
  draft_html MEDIUMTEXT NULL,
  draft_saved_at DATETIME(3) NULL,
  draft_saved_by VARCHAR(255) NULL,
  UNIQUE KEY form_templates_newsletter (mandant_id),
  UNIQUE KEY form_templates_form (form_id),
  CONSTRAINT form_templates_newsletter FOREIGN KEY (mandant_id) REFERENCES mandanten (id) ON DELETE CASCADE,
  CONSTRAINT form_templates_form FOREIGN KEY (form_id) REFERENCES optin_ways (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- What was published before, newest first; the program offers the last 30.
CREATE TABLE form_template_versions (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  template_id BIGINT UNSIGNED NOT NULL,
  html MEDIUMTEXT NOT NULL,
  -- NULL: the template the program brings along.
  published_at DATETIME(3) NULL,
  published_by VARCHAR(255) NULL,
  replaced_at DATETIME(3) NOT NULL,
  KEY form_template_versions_template (template_id, replaced_at),
  CONSTRAINT form_template_versions_template FOREIGN KEY (template_id) REFERENCES form_templates (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Styles of the newsletter's website, for the preview only.
CREATE TABLE form_looks (
  mandant_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
  page_url VARCHAR(500) NOT NULL,
  css MEDIUMTEXT NOT NULL,
  -- JSON: the elements around the form, and the styles that could not be read.
  around TEXT NOT NULL,
  missing TEXT NOT NULL,
  loaded_at DATETIME(3) NOT NULL,
  CONSTRAINT form_looks_newsletter FOREIGN KEY (mandant_id) REFERENCES mandanten (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

ALTER TABLE optin_ways
  -- "website": the fields stand in the page (as before); "system": the page asks for them.
  ADD COLUMN field_source VARCHAR(10) NOT NULL DEFAULT 'website',
  ADD COLUMN heading VARCHAR(200) NULL,
  ADD COLUMN button_label VARCHAR(80) NULL,
  -- NULL: the sentence of the program.
  ADD COLUMN consent_text VARCHAR(600) NULL,
  -- When a website first asked for the fields: from then on changes show there.
  ADD COLUMN embed_seen_at DATETIME(3) NULL;

-- The right to change the HTML goes to those who manage roles; who only manages forms does not get it.
INSERT IGNORE INTO role_rights (role_id, `right`)
SELECT role_id, 'forms.edit_html' FROM role_rights WHERE `right` = 'gruppen.verwalten';
INSERT IGNORE INTO user_group_rights (group_id, `right`)
SELECT group_id, 'forms.edit_html' FROM user_group_rights WHERE `right` = 'gruppen.verwalten';
