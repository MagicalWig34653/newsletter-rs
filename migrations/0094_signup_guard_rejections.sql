-- Card 3D2D4F65: rejections by website, form and step. Numbers only: a host name, a form id, a reason and a count per
-- day, no address of a visitor and no page address. Adding only: an older version ignores the table.
CREATE TABLE signup_guard_rejections (
  day BIGINT UNSIGNED NOT NULL,
  integration VARCHAR(100) CHARACTER SET ascii NOT NULL,
  -- empty: no web page named itself; `*`: not kept by itself
  hostname VARCHAR(100) CHARACTER SET ascii NOT NULL,
  -- id of the form; empty: none
  form VARCHAR(40) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  step VARCHAR(8) CHARACTER SET ascii NOT NULL,
  reason VARCHAR(64) CHARACTER SET ascii NOT NULL,
  count BIGINT UNSIGNED NOT NULL,
  PRIMARY KEY (day, integration, hostname, form, step, reason)
) ENGINE=InnoDB;
