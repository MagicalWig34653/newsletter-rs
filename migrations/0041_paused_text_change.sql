-- Card D3F4F627: the text of a paused send can be corrected. The changed version needs a new test mail and its
-- code before the send goes on; the time of the last change tells the report who got an earlier version.
ALTER TABLE campaigns
    ADD COLUMN text_changed_at DATETIME(3) NULL,
    ADD COLUMN release_pending BOOLEAN NOT NULL DEFAULT FALSE;
