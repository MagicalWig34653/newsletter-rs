-- "Removed" next to "locked" (card 4D51570F): set when a person is removed from their only customer, which
-- locks the account. Only meaningful while disabled_at is set. Additive: the previous image ignores it.
ALTER TABLE users ADD COLUMN removed_at DATETIME(3) NULL;
