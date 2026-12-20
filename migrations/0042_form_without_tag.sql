-- Card 2C527233: a form without tag is the newsletter signup itself. Only one relaxed column: the previous image
-- joins the tag and therefore just hides such forms after a rollback.
ALTER TABLE optin_ways MODIFY tag_id BIGINT UNSIGNED NULL;
