-- Scheduled send (card 5DF8E4E1): the time chosen at release. NULL = sent at once. The deliveries carry the same
-- time in next_attempt_at, so an older image still sends at the right time.
ALTER TABLE campaigns ADD COLUMN scheduled_at DATETIME(3) NULL;
