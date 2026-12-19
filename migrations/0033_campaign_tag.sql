-- Card 03B32A13: a campaign can go to the people of one tag instead of the subscribers (NULL = as before).
-- Additive only. No foreign key on purpose: a deleted tag must leave the draft without recipients, never fall
-- back to the whole list (ON DELETE SET NULL would do exactly that).
ALTER TABLE campaigns ADD COLUMN tag_id BIGINT UNSIGNED NULL;
