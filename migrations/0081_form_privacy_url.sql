-- Privacy address of a single form (https:// or an anchor on its page); NULL: the newsletter's address.
ALTER TABLE optin_ways ADD COLUMN privacy_url VARCHAR(500) NULL;
