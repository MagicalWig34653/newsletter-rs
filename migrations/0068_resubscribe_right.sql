-- Resubscribing unsubscribed addresses without a confirmation mail (card 3E487ABA). Additive only: the previous
-- image ignores the right. It goes to the groups that manage groups (the "Verwaltung" of each customer).
INSERT IGNORE INTO user_group_rights (group_id, `right`)
SELECT group_id, 'contacts.resubscribe_unconfirmed' FROM user_group_rights WHERE `right` = 'gruppen.verwalten';
