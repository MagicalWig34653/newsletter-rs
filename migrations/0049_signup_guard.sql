-- Card C613767C: protection against automated signups (torwache core). Per customer: switched on at all, and per way
-- in (signup page on the system address, signup page on the customer's domain, forms on the customer's website).
-- Additive only: the previous image keeps running after a rollback.
CREATE TABLE signup_guard_settings (
  mandant_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
  enabled TINYINT(1) NOT NULL DEFAULT 0,
  system_on TINYINT(1) NOT NULL DEFAULT 1,
  domain_on TINYINT(1) NOT NULL DEFAULT 1,
  forms_on TINYINT(1) NOT NULL DEFAULT 1,
  -- one host per line: the websites the forms are on
  form_hosts VARCHAR(2000) NOT NULL DEFAULT '',
  updated_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
  CONSTRAINT signup_guard_settings_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Tasks that were already redeemed: each counts once, also across restarts and replicas.
CREATE TABLE signup_guard_used (
  id VARCHAR(64) CHARACTER SET ascii COLLATE ascii_bin NOT NULL PRIMARY KEY,
  until_ms BIGINT UNSIGNED NOT NULL,
  KEY signup_guard_used_until (until_ms)
) ENGINE=InnoDB;

-- Numbers only, never an address: per way, name, hour or day.
CREATE TABLE signup_guard_counts (
  resolution VARCHAR(4) CHARACTER SET ascii NOT NULL,
  time_ms BIGINT UNSIGNED NOT NULL,
  integration VARCHAR(100) CHARACTER SET ascii NOT NULL,
  name VARCHAR(64) CHARACTER SET ascii NOT NULL,
  count BIGINT UNSIGNED NOT NULL,
  PRIMARY KEY (resolution, time_ms, integration, name)
) ENGINE=InnoDB;
