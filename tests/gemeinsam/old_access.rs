//! Data of the version before roles, and the rights that version grants from it. Shared by the conversion test
//! and the end-to-end test.

use newsletter::benutzer::RECHTE;
use newsletter::permissions::NEWSLETTER_RIGHTS;
use sqlx::mysql::MySqlPool;
use std::collections::{BTreeMap, BTreeSet};

/// Three newsletters with rights groups as the previous version writes them. Groups 1 and 2 (`Verwaltung`,
/// `Adresspflege`) of the first one come from the migrations.
pub const OLD: &str = "
UPDATE mandanten SET name = 'Beispielpraxis' WHERE id = 1;
INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein'), (3, 'Beispielladen', 'laden');
INSERT INTO newsletters (id, mandant_id, kennung, name, standard) VALUES
  (1, 1, 'praxis', 'Newsletter 1', 1), (2, 2, 'verein', 'Newsletter 1', 1), (3, 3, 'laden', 'Newsletter 1', 1);

-- The same groups again at the second newsletter, a different „Verwaltung“ at the third.
INSERT INTO user_groups (id, mandant_id, name, description) VALUES
  (11, 2, 'Verwaltung', 'Alles'), (12, 2, 'Adresspflege', 'Adressen'), (13, 3, 'Verwaltung', 'Nur ansehen'),
  (14, 2, 'Redaktion', 'Schreibt'), (15, 3, 'Ohne Liste', ''), (16, 3, 'Niemand', '');
INSERT INTO user_group_rights (group_id, `right`)
  SELECT 11, `right` FROM user_group_rights WHERE group_id = (SELECT id FROM user_groups WHERE mandant_id = 1 AND name = 'Verwaltung');
INSERT INTO user_group_rights (group_id, `right`)
  SELECT 12, `right` FROM user_group_rights WHERE group_id = (SELECT id FROM user_groups WHERE mandant_id = 1 AND name = 'Adresspflege');
INSERT INTO user_group_rights (group_id, `right`) VALUES
  (13, 'kontakte.lesen'), (13, 'benutzer.verwalten'),
  (14, 'versand.lesen'), (14, 'versand.bearbeiten'), (14, 'einstellungen.lesen'),
  (15, 'versand.freigeben'), (15, 'mailserver.verwalten'),
  (16, 'kontakte.export');
UPDATE user_groups SET alle_newsletter = 0 WHERE id IN (14, 15);
INSERT INTO gruppe_newsletter (group_id, newsletter_id) VALUES (14, 2);

INSERT INTO users (id, email, name, superadmin) VALUES
  (1, 'chef@example.test', 'Chef', 1), (2, 'mia@example.test', 'Mia', 0), (3, 'noah@example.test', 'Noah', 0),
  (4, 'gesperrt@example.test', 'Gesperrt', 0), (5, 'ohne-gruppe@example.test', 'Ohne Gruppe', 0),
  (6, 'zwei@example.test', 'Zwei', 0);
UPDATE users SET disabled_at = '2026-01-01' WHERE id = 4;
INSERT INTO mandant_mitglieder (mandant_id, user_id) VALUES
  (1, 1), (1, 2), (2, 2), (3, 3), (2, 4), (1, 5), (2, 6), (3, 6);
INSERT INTO user_group_members (user_id, group_id)
  SELECT 2, id FROM user_groups WHERE mandant_id = 1 AND name = 'Adresspflege';
INSERT INTO user_group_members (user_id, group_id) VALUES (2, 14), (2, 12), (3, 13), (3, 15), (4, 11), (6, 14), (6, 13);
";

pub type Rights = BTreeMap<(u64, u64), BTreeSet<String>>;

/// The rights as the previous version grants them, straight from its tables: the union over the groups of a member
/// at that newsletter; a newsletter right only counts if the group covers the newsletter's list. Superadmins: all.
/// Locked accounts are counted with what they get back when unlocked.
/// The one addition on purpose: migration 0101 gives the new right for the HTML of forms to those who manage roles, who
/// could give it to themselves anyway.
pub async fn rights_before(pool: &MySqlPool) -> Rights {
    let members: Vec<(u64, u64, i64)> = sqlx::query_as(
        "SELECT u.id, m.id, CAST(u.superadmin AS SIGNED) FROM users u CROSS JOIN mandanten m \
         WHERE u.superadmin <> 0 OR EXISTS (SELECT 1 FROM mandant_mitglieder k WHERE k.user_id = u.id \
           AND k.mandant_id = m.id)",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut all = Rights::new();
    for (user, newsletter, superadmin) in members {
        let mut set = BTreeSet::new();
        if superadmin != 0 {
            set = RECHTE.iter().map(|(r, _)| (*r).to_string()).collect();
        } else {
            let rows: Vec<(String, i64)> = sqlx::query_as(
                "SELECT r.`right`, CAST(g.alle_newsletter <> 0 OR EXISTS (SELECT 1 FROM gruppe_newsletter gn \
                   JOIN newsletters n ON n.id = gn.newsletter_id WHERE gn.group_id = g.id AND n.mandant_id = ?) \
                   AS SIGNED) FROM user_group_members m JOIN user_groups g ON g.id = m.group_id \
                 JOIN user_group_rights r ON r.group_id = g.id WHERE m.user_id = ? AND g.mandant_id = ?",
            )
            .bind(newsletter)
            .bind(user)
            .bind(newsletter)
            .fetch_all(pool)
            .await
            .unwrap();
            for (right, list_covered) in rows {
                if right == "gruppen.verwalten" && list_covered != 0 {
                    set.insert("forms.edit_html".to_string());
                }
                if list_covered != 0 || !NEWSLETTER_RIGHTS.contains(&right.as_str()) {
                    set.insert(right);
                }
            }
        }
        if !set.is_empty() {
            all.insert((user, newsletter), set);
        }
    }
    all
}
