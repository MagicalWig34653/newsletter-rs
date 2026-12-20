-- A link that resets an access: using it removes the password and the passkeys that existed before (card A47DE3A2).
ALTER TABLE setup_links ADD COLUMN replaces_access TINYINT(1) NOT NULL DEFAULT 0;
