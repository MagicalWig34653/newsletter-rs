-- Zufälliger Freigabe-Code der letzten Test-Mail. Er steht nur in der Test-Mail selbst; freigeben kann
-- also nur, wer die Test-Mail gelesen hat (oder sie sich vorlesen lässt).
ALTER TABLE campaigns ADD COLUMN test_code CHAR(6) NULL;
