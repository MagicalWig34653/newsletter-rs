-- Card 03B32A13: a campaign can go to several tags, joined with "or" or "and".
-- `campaigns.tag_id` stays the audience switch: NULL = subscribers, a number = that one tag, 0 = the tags listed
-- in `campaign_tags`. Existing drafts need no change, and an older image reads 0 as "no such tag" (nobody gets
-- mail) instead of falling back to the whole list.
ALTER TABLE campaigns ADD COLUMN tag_match_all BOOLEAN NOT NULL DEFAULT FALSE;
CREATE TABLE campaign_tags (
  campaign_id BIGINT UNSIGNED NOT NULL,
  tag_id BIGINT UNSIGNED NOT NULL,
  PRIMARY KEY (campaign_id, tag_id),
  CONSTRAINT fk_campaign_tags_campaign FOREIGN KEY (campaign_id) REFERENCES campaigns (id) ON DELETE CASCADE
);
