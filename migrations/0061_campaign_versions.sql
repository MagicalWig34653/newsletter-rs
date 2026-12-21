-- Card 7B5355B7 (concept 6, "Fassungen"): earlier versions of a draft. Before a save changes the draft, the content
-- as it was is kept here: at most one every 2 minutes, always before somebody else's change, before blocks become
-- HTML and before an earlier version is restored; the last 30 per draft. Adding only.
CREATE TABLE campaign_versions (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    campaign_id BIGINT UNSIGNED NOT NULL,
    subject     VARCHAR(255) NOT NULL,
    body_text   MEDIUMTEXT NOT NULL,
    body_html   MEDIUMTEXT NULL,
    blocks      LONGTEXT NULL,
    text_manual BOOLEAN NOT NULL,
    -- When and by whom this content had been saved (the draft's `edited_at`/`edited_by` at that time).
    edited_at   DATETIME(3) NULL,
    edited_by   BIGINT UNSIGNED NULL,
    kept_at     DATETIME(3) NOT NULL,
    KEY campaign_versions_campaign (campaign_id, kept_at),
    CONSTRAINT campaign_versions_campaign_fk FOREIGN KEY (campaign_id) REFERENCES campaigns (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
