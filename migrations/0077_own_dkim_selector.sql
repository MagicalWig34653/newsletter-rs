-- Senders with their own key lost the selector when they were changed and then sent unsigned (card 5F2552BF).
UPDATE senders SET dkim_selector = CONCAT('nl', id)
WHERE dkim_mode = 'own' AND dkim_private_key IS NOT NULL AND (dkim_selector IS NULL OR dkim_selector = '');
