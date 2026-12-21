-- Card 120147AB: the tags of a draft sit in three buckets, "all of them", "at least one" and "none of them", the
-- same as the filter on the page "Empfänger". Existing drafts keep their meaning: "or" becomes "at least one",
-- "and" becomes "all of them". A draft with one tag still stores it in `campaigns.tag_id` and has no rows here.
ALTER TABLE campaign_tags ADD COLUMN bucket VARCHAR(4) NOT NULL DEFAULT 'any';
UPDATE campaign_tags s JOIN campaigns k ON k.id = s.campaign_id SET s.bucket = 'all' WHERE k.tag_match_all;
