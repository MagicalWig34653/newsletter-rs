-- Why a delivery failed, noted when it fails: whether it may be sent again (card 8F648176).
-- NULL for deliveries that failed before this column existed.
ALTER TABLE deliveries ADD COLUMN failure_group VARCHAR(16) NULL;
