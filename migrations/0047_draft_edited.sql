-- Card 75584588: the draft view saves by itself and says "saved … ago by …". Additive: the previous image
-- ignores both columns.
ALTER TABLE campaigns
    ADD COLUMN edited_at DATETIME(3) NULL,
    ADD COLUMN edited_by BIGINT UNSIGNED NULL;
