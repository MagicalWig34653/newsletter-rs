ALTER TABLE optin_ways
  ADD COLUMN integration VARCHAR(8) NOT NULL DEFAULT 'domain' CHECK (integration IN ('domain', 'php')),
  ADD COLUMN confirmation_mail TINYINT(1) NULL,
  ADD COLUMN published TINYINT(1) NOT NULL DEFAULT 1,
  ADD COLUMN test_email VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NULL,
  ADD COLUMN test_since DATETIME(3) NULL;

-- Keep the behavior of previously embedded forms and their existing public IDs.
UPDATE optin_ways w
JOIN tags t ON t.id = w.tag_id
SET w.confirmation_mail = t.bestaetigungsmail;
