-- Fingerabdruck (SHA-256) der Fassung, die zuletzt als Test-Mail verschickt wurde. Die Freigabe über den
-- Assistenten verlangt, dass genau diese Fassung getestet wurde.
ALTER TABLE campaigns ADD COLUMN tested_hash CHAR(64) NULL;
