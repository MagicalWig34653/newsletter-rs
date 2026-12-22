-- Card 0192E472: a tag has no confirmation switch any more. Forms saved before they had their own switch take over
-- what their tag said; the column tags.bestaetigungsmail stays for the way back to the previous version.
UPDATE optin_ways w JOIN tags t ON t.id = w.tag_id SET w.confirmation_mail = t.bestaetigungsmail
WHERE w.confirmation_mail IS NULL;
