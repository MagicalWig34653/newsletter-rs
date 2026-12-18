-- Card B21060E7: opt-in ways per customer. A way is a form for any website: the embed code posts straight to
-- `/api/ways/<public_id>`, the confirmed entry sets the way's tag (same double opt-in as the interest list).
-- Additive only: the previous image keeps running after a rollback.
CREATE TABLE optin_ways (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,
  public_id CHAR(22) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  name VARCHAR(100) NOT NULL,
  tag_id BIGINT UNSIGNED NOT NULL,
  turnstile TINYINT(1) NOT NULL DEFAULT 0,
  turnstile_site_key VARCHAR(100) NULL,
  created_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
  UNIQUE KEY optin_ways_public (public_id),
  UNIQUE KEY optin_ways_name (mandant_id, name),
  CONSTRAINT optin_ways_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id),
  CONSTRAINT optin_ways_tag FOREIGN KEY (tag_id) REFERENCES tags (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
