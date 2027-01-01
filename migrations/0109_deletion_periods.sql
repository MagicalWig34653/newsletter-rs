-- Card 934BA115: addresses that nobody confirmed and addresses that unsubscribed long ago go by themselves, once
-- somebody has switched that on for the newsletter. NULL = off: an update deletes nothing.
-- Only additions, so the previous image keeps running.

ALTER TABLE mandanten
    -- Unsubscribed addresses go at the end of the n-th year after the one they unsubscribed in.
    ADD COLUMN deletion_years  TINYINT UNSIGNED NULL,
    -- Nothing goes before this moment.
    ADD COLUMN deletion_from   DATETIME(3) NULL,
    ADD COLUMN deletion_set_at DATETIME(3) NULL,
    ADD COLUMN deletion_set_by VARCHAR(200) NULL;
