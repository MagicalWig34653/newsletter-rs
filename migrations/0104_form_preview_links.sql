-- The draft of a form on its real page (card 656D40E8, part 2): links that work for an hour. Additive: the previous
-- image ignores the table and the column.
CREATE TABLE form_preview_links (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  -- SHA-256 of the token; the link itself is shown once and not stored.
  token_hash CHAR(64) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  mandant_id BIGINT UNSIGNED NOT NULL,
  -- NULL: the draft of the newsletter's template, for every form that uses it.
  form_id BIGINT UNSIGNED NULL,
  -- Who made it; NULL for the assistant without a person.
  user_id BIGINT UNSIGNED NULL,
  expires_at DATETIME(3) NOT NULL,
  UNIQUE KEY form_preview_links_token (token_hash),
  KEY form_preview_links_expires (expires_at),
  CONSTRAINT form_preview_links_newsletter FOREIGN KEY (mandant_id) REFERENCES mandanten (id) ON DELETE CASCADE,
  CONSTRAINT form_preview_links_form FOREIGN KEY (form_id) REFERENCES optin_ways (id) ON DELETE CASCADE,
  CONSTRAINT form_preview_links_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- The page the last link of the form led to, offered again.
ALTER TABLE optin_ways ADD COLUMN preview_page VARCHAR(500) NULL;
