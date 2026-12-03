-- Fehlversuche mit dem Freigabe-Code; nach fünf gilt der Code nicht mehr (neue Test-Mail nötig).
ALTER TABLE campaigns ADD COLUMN test_code_fails INT UNSIGNED NOT NULL DEFAULT 0;
