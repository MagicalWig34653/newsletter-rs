-- Card E81257AE: whether signing up again without a tag (signup page, form, website) sends the mail
-- "Sie sind bereits angemeldet". On by default, also for existing newsletters. Forms with a tag always send it.
ALTER TABLE mandanten ADD COLUMN already_subscribed_mail TINYINT(1) NOT NULL DEFAULT 1;
