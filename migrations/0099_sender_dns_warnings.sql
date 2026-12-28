-- Keep advisory DNS findings distinct in the administration. Existing status consumers use dns_missing.
ALTER TABLE senders ADD COLUMN IF NOT EXISTS dns_warnings VARCHAR(200) NOT NULL DEFAULT '';
