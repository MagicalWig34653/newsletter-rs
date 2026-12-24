-- People who have had access are never added to the first newsletter again at a start. The default 0 marks rows
-- written by an image from before the newsletters were separated (see `mitgliedschaften_nachziehen`). Expand only.
ALTER TABLE users ADD COLUMN placed TINYINT(1) NOT NULL DEFAULT 0;
UPDATE users u SET placed = 1
WHERE EXISTS (SELECT 1 FROM mandant_mitglieder k WHERE k.user_id = u.id)
   OR EXISTS (SELECT 1 FROM access_grants g WHERE g.user_id = u.id);
