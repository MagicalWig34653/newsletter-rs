-- Signup page per newsletter (card AB3A585F): switched off, its address answers with a neutral page. Expand only:
-- the previous image keeps running and shows the page.
ALTER TABLE mandanten ADD COLUMN signup_page TINYINT(1) NOT NULL DEFAULT 1;
