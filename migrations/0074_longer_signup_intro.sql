-- Card DD603CB1 (concept "Anmelde-Mails", stage F): the introduction of the signup page takes up to 1000 characters
-- with paragraphs. Only widens the columns: the previous image keeps running after a rollback.
ALTER TABLE mandanten MODIFY COLUMN einleitung VARCHAR(1000) NULL;
ALTER TABLE newsletters MODIFY COLUMN einleitung VARCHAR(1000) NULL;
