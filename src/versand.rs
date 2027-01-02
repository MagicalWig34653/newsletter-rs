//! Newsletter sending: drafts, approval, throttled sending in the background and report.

use crate::mailer::{Mailer, SendError};
use crate::permissions::Scope;
use crate::status_words::{capitalized, word};
use crate::store::{Contact, Store, StoreError, contact_by_id, millis};
use chrono::{DateTime, Duration, NaiveDateTime, Utc};

/// A newsletter.
#[derive(Debug, Clone, PartialEq, Eq, Default, sqlx::FromRow)]
pub struct Campaign {
    pub id: u64,
    /// Customer the newsletter belongs to.
    pub mandant_id: u64,
    pub subject: String,
    pub body_text: String,
    pub body_html: Option<String>,
    pub status: String,
    pub created_at: NaiveDateTime,
    pub approved_at: Option<NaiveDateTime>,
    pub finished_at: Option<NaiveDateTime>,
    /// Chosen mail server; `None` = default mail server at the time of sending.
    pub mailserver_id: Option<u64>,
    /// Time chosen at release; `None` = sent at once.
    pub scheduled_at: Option<NaiveDateTime>,
    /// Audience switch: `None` = the newsletter's subscribers, a number = that tag, `0` = several tags.
    pub tag_id: Option<u64>,
    /// Only for an older image reading the same row: all tags are in the bucket "all" and there are several.
    #[sqlx(rename = "tag_match_all")]
    pub match_all: bool,
    /// The chosen tags, by name; they filter who gets the mail.
    #[sqlx(skip)]
    pub tags: Vec<CampaignTag>,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct CampaignTag {
    pub id: u64,
    /// Current name; `None` if the tag was deleted.
    pub name: Option<String>,
    /// Where the tag sits: `all` (everybody has to have it), `any` (at least one of these) or `none` (nobody may have it).
    pub bucket: String,
}

/// The tags of an audience in the three buckets of the filter on the page "Empfänger".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagSet {
    pub all: Vec<u64>,
    pub any: Vec<u64>,
    pub none: Vec<u64>,
}

impl TagSet {
    /// The older choice: tags with the word "and" or "or".
    pub fn legacy(ids: &[u64], all: bool) -> Self {
        let ids = ids.to_vec();
        if all && ids.len() > 1 {
            Self {
                all: ids,
                ..Self::default()
            }
            .sorted()
        } else {
            Self {
                any: ids,
                ..Self::default()
            }
            .sorted()
        }
    }

    fn sorted(mut self) -> Self {
        for bucket in [&mut self.all, &mut self.any, &mut self.none] {
            bucket.sort_unstable();
            bucket.dedup();
        }
        self
    }

    /// The choice of a request: the three buckets, or the older `tags` with the word "and"/"or". `None` = not given.
    pub fn from_request(
        tags: Option<&[u64]>,
        word: Option<&str>,
        buckets: [Option<&[u64]>; 3],
    ) -> Result<Option<Self>, &'static str> {
        if buckets.iter().all(Option::is_none) {
            return match tags {
                None => Ok(None),
                Some(ids) => {
                    let all = match_all(ids.len(), word)?;
                    Self::legacy(ids, all).checked().map(Some)
                }
            };
        }
        if tags.is_some() {
            return Err(
                "Bitte entweder tags oder die drei Fächer tags_all, tags_any und tags_none angeben.",
            );
        }
        let [all, any, none] = buckets.map(|b| b.unwrap_or_default().to_vec());
        Self { all, any, none }.checked().map(Some)
    }

    /// Sorted, without doubles; `Err` if a tag sits in two buckets.
    pub fn checked(self) -> Result<Self, &'static str> {
        let set = self.sorted();
        let mut seen = std::collections::HashSet::new();
        if set.ids().any(|t| !seen.insert(t)) {
            return Err("Ein Tag kann nur in einem Fach stehen.");
        }
        Ok(set)
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.any.is_empty() && self.none.is_empty()
    }

    /// Every tag of the choice.
    pub fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.all.iter().chain(&self.any).chain(&self.none).copied()
    }

    /// The tags a person has to carry (not the excluded ones).
    pub fn wanted(&self) -> Vec<u64> {
        self.all.iter().chain(&self.any).copied().collect()
    }

    /// Whether the old columns can say the same: one bucket, no excluded tag.
    pub fn is_plain(&self) -> bool {
        self.none.is_empty() && (self.all.is_empty() || self.any.is_empty())
    }
}

/// Several tags need the word "and" or "or"; returns whether a person needs all of them.
pub fn match_all(tags: usize, word: Option<&str>) -> Result<bool, &'static str> {
    match word {
        _ if tags < 2 => Ok(false),
        Some("all") => Ok(true),
        Some("any") => Ok(false),
        _ => {
            Err("Bei mehreren Tags bitte wählen: „und“ (alle Tags) oder „oder“ (mindestens einer).")
        }
    }
}

/// How many get the campaign, and (tag campaigns only) how many carry the tag but did not subscribe to the newsletter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Audience {
    pub recipients: u64,
    pub without_proof: u64,
    /// Who is left out, one entry per reason; empty when nobody is.
    pub excluded: Vec<Excluded>,
}

/// State of one draft as the draft list and the assistant show it.
#[derive(Debug, Clone)]
pub struct DraftState {
    pub recipients: u64,
    /// A test mail went out for exactly this version.
    pub tested: bool,
    pub changed_at: NaiveDateTime,
    /// Name of the person who changed it last, if that was a person.
    pub changed_by: Option<String>,
}

/// People left out of an audience for one reason.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Excluded {
    /// Stable key: `undeliverable`, `unsubscribed`, `pending` or `not_subscribed`.
    pub reason: &'static str,
    /// The reason in words for the person.
    pub label: String,
    pub count: u64,
}

/// The audience in words, for test mail and assistant.
pub fn audience_phrase(c: &Campaign, recipients: u64) -> String {
    if c.tag_id.is_none() {
        let subscribed = if recipients == 1 {
            "angemeldeten"
        } else {
            "angemeldete"
        };
        return format!("{recipients} {subscribed} Empfänger");
    }
    let people = if recipients == 1 {
        "Person"
    } else {
        "Personen"
    };
    format!("{recipients} {people} {}", c.with_tags())
}

/// Second sentence for tag campaigns: who carries the tags and still gets nothing.
pub fn without_proof_phrase(c: &Campaign, n: u64) -> Option<String> {
    let several = c.tags.len() > 1;
    let tags = if several { "passende Tags" } else { "den Tag" };
    let how = "den Newsletter nicht abonniert";
    match n {
        0 => None,
        1 => Some(format!(
            "1 weitere Person hat {tags}, aber {how}, und bekommt die Mail nicht."
        )),
        n => Some(format!(
            "{n} weitere Personen haben {tags}, aber {how}, und bekommen die Mail nicht."
        )),
    }
}

/// Names in „quotes“ joined as `„A“, „B“ und „C“`.
fn quoted(tags: &[&CampaignTag], word: &str) -> String {
    let names: Vec<String> = tags
        .iter()
        .map(|t| format!("„{}“", t.name.as_deref().unwrap_or("(gelöscht)")))
        .collect();
    match names.split_last() {
        None => "„(gelöscht)“".into(),
        Some((last, [])) => last.clone(),
        Some((last, first)) => format!("{} {word} {last}", first.join(", ")),
    }
}

impl Campaign {
    /// The chosen time of a send that is still waiting for it.
    pub fn planned(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        self.scheduled_at
            .map(|t| t.and_utc())
            .filter(|t| *t > now && matches!(self.status.as_str(), "approved" | "paused"))
    }

    /// The state in words; a planned send names its time.
    pub fn state_phrase(&self, now: DateTime<Utc>) -> String {
        match self.planned(now).filter(|_| self.status == "approved") {
            Some(at) => format!("geplant für {}", crate::german_time::german_moment(at)),
            None => zustand(&self.status).to_string(),
        }
    }

    /// Sets the audience: no tag = the subscribers.
    pub fn set_tags(&mut self, tags: Vec<CampaignTag>) {
        self.tag_id = match tags.as_slice() {
            [] => None,
            [one] if one.bucket == "any" => Some(one.id),
            _ => Some(0),
        };
        self.tags = tags;
    }

    /// Several tags and everybody has to have all of them (the older "and").
    fn several_all(&self) -> bool {
        let set = self.tag_set();
        set.all.len() > 1 && set.is_plain()
    }

    /// The audience of these tags in words, `mit dem Tag „A“ …`; empty without a tag.
    pub fn sentence(tags: Vec<CampaignTag>) -> String {
        if tags.is_empty() {
            return String::new();
        }
        let mut tags = tags;
        tags.sort_by_key(|t| (t.name.is_none(), t.name.clone(), t.id));
        let c = Campaign {
            tag_id: Some(0),
            tags,
            ..Campaign::default()
        };
        c.with_tags()
    }

    /// The tags in their buckets.
    pub fn tag_set(&self) -> TagSet {
        let mut set = TagSet::default();
        for t in &self.tags {
            match t.bucket.as_str() {
                "all" => set.all.push(t.id),
                "none" => set.none.push(t.id),
                _ => set.any.push(t.id),
            }
        }
        set
    }

    fn in_bucket(&self, bucket: &str) -> Vec<&CampaignTag> {
        self.tags.iter().filter(|t| t.bucket == bucket).collect()
    }

    /// `„A“, „B“ und „C“` (or `… oder „C“`), a deleted tag as „(gelöscht)“. Only the tags a person has to carry.
    pub fn tag_names(&self) -> String {
        let wanted: Vec<&CampaignTag> = self.tags.iter().filter(|t| t.bucket != "none").collect();
        let word = if self.in_bucket("any").is_empty() || !self.in_bucket("all").is_empty() {
            "und"
        } else {
            "oder"
        };
        quoted(&wanted, word)
    }

    /// `für „A“ …` for the reader's footer. A deleted tag never caused a mail, so no placeholder is named.
    pub fn footer_tags(&self) -> String {
        let mut live = self.clone();
        live.tags.retain(|t| t.name.is_some() && t.bucket != "none");
        if live.tags.is_empty() {
            "dafür".into()
        } else {
            format!("für {}", live.tag_names())
        }
    }

    /// `Nur „A“ beenden` for the link in the reader's footer that keeps the newsletter.
    pub fn end_tags_label(&self) -> String {
        match self.footer_tags().strip_prefix("für ") {
            Some(tags) => format!("Nur {tags} beenden"),
            None => "Nur diese Mails beenden".into(),
        }
    }

    /// `Tag „A“`, `Tags „A“ und „B“` or `Tag „A“ oder „B“`; with several buckets
    /// `Tag „A“ sowie mindestens einer der Tags „B“ oder „C“, ohne Tag „D“`.
    pub fn tags_label(&self) -> String {
        if self.tag_set().is_plain() {
            let noun = if self.several_all() { "Tags" } else { "Tag" };
            return format!("{noun} {}", self.tag_names());
        }
        self.mixed(false)
    }

    /// `mit dem Tag „A“` / `mit den Tags „A“ und „B“` / `mit dem Tag „A“ sowie …, ohne den Tag „D“`.
    pub fn with_tags(&self) -> String {
        if self.tag_set().is_plain() {
            let article = if self.several_all() { "den" } else { "dem" };
            return format!("mit {article} {}", self.tags_label());
        }
        self.mixed(true)
    }

    /// How a mixed choice reads; `with` for after „mit“ (dative).
    fn mixed(&self, with: bool) -> String {
        let (all, any, none) = (
            self.in_bucket("all"),
            self.in_bucket("any"),
            self.in_bucket("none"),
        );
        let mut wanted = vec![];
        if !all.is_empty() {
            let (one, many) = if with {
                ("dem Tag", "den Tags")
            } else {
                ("Tag", "Tags")
            };
            let noun = if all.len() == 1 { one } else { many };
            wanted.push(format!("{noun} {}", quoted(&all, "und")));
        }
        if !any.is_empty() {
            wanted.push(match (any.len(), with) {
                (1, true) => format!("dem Tag {}", quoted(&any, "oder")),
                (1, false) => format!("Tag {}", quoted(&any, "oder")),
                (_, true) => format!("mindestens einem der Tags {}", quoted(&any, "oder")),
                (_, false) => format!("mindestens einer der Tags {}", quoted(&any, "oder")),
            });
        }
        let mut text = if wanted.is_empty() {
            String::new()
        } else if with {
            format!("mit {}", wanted.join(" sowie "))
        } else {
            wanted.join(" sowie ")
        };
        if !none.is_empty() {
            let (one, many) = if with {
                ("den Tag", "die Tags")
            } else {
                ("Tag", "Tags")
            };
            let noun = if none.len() == 1 { one } else { many };
            let part = format!("ohne {noun} {}", quoted(&none, "und"));
            text = if text.is_empty() {
                part
            } else {
                format!("{text}, {part}")
            };
        }
        text
    }

    /// For „Niemand hat sich selbst für … eingetragen“: the tags a person has to carry.
    pub fn entry_tags(&self) -> String {
        if self.tag_set().is_plain() {
            let article = if self.several_all() {
                "die Tags"
            } else {
                "den Tag"
            };
            format!("{article} {}", self.tag_names())
        } else {
            self.tags_label()
        }
    }
}

/// An entry of the person (`c`) for one tag that they made themselves and did not take back.
fn own_entry(tag: u64) -> String {
    format!(
        "ta.contact_id = c.id AND ta.tag_id = {tag} AND ta.widerrufen_at IS NULL \
         AND (ta.confirmed_at IS NOT NULL OR ta.ohne_bestaetigung = 1)"
    )
}

/// The person (`c`) has the tag set; removing it by hand therefore also stops the send.
fn has_tag(tag: u64) -> String {
    format!(
        "EXISTS (SELECT 1 FROM contact_tags ct WHERE ct.contact_id = c.id AND ct.tag_id = {tag})"
    )
}

/// One condition per tag, joined with "and" or "or"; no tag matches nobody.
fn join_tags(tags: &[u64], all: bool, one: impl Fn(u64) -> String) -> String {
    let parts: Vec<String> = tags.iter().map(|t| format!("({})", one(*t))).collect();
    if parts.is_empty() {
        return "FALSE".into();
    }
    format!("({})", parts.join(if all { " AND " } else { " OR " }))
}

/// The person (`c`) subscribed to `newsletter` (an SQL expression). With only one newsletter, `contacts` alone counts.
fn subscriber(newsletter: &str) -> String {
    // nl-frei: building block for count and release, names people only after `versand_gate` or `versand_pruefen`
    format!(
        "(c.status = 'subscribed' AND (EXISTS (SELECT 1 FROM abos ea \
         WHERE ea.contact_id = c.id AND ea.newsletter_id = {newsletter} AND ea.status = 'subscribed') \
         OR (SELECT COUNT(*) FROM newsletters en WHERE en.mandant_id = c.mandant_id) = 1))"
    )
}

/// The person has the tag and entered it themselves.
fn entered(tag: u64) -> String {
    format!(
        "{} AND EXISTS (SELECT 1 FROM tag_anmeldungen ta WHERE {})",
        has_tag(tag),
        own_entry(tag)
    )
}

/// A tag is a filter: whoever has it (from import, staff or a form) and subscribed to the newsletter gets the mail.
/// A signup through a form with a tag is a subscription; whoever left the newsletter gets nothing, whatever tags they have.
fn reached(tags: &TagSet, newsletter: &str) -> String {
    let subscribed = subscriber(newsletter);
    let wanted = wanted_part(tags, has_tag);
    let mut parts = vec!["c.status <> 'cleaned'".to_string(), subscribed];
    parts.extend(wanted);
    parts.extend(none_part(tags));
    format!("({})", parts.join(" AND "))
}

/// The wanted tags (`one` says what a person needs for each): all of the first bucket and one of the second.
fn wanted_part(tags: &TagSet, one: impl Fn(u64) -> String) -> Option<String> {
    let all = (!tags.all.is_empty()).then(|| join_tags(&tags.all, true, &one));
    let any = (!tags.any.is_empty()).then(|| join_tags(&tags.any, false, &one));
    match (all, any) {
        (Some(a), Some(b)) => Some(format!("({a} AND {b})")),
        (a, b) => a.or(b),
    }
}

/// Nobody may have one of the excluded tags.
fn none_part(tags: &TagSet) -> Option<String> {
    (!tags.none.is_empty()).then(|| format!("NOT {}", join_tags(&tags.none, false, has_tag)))
}

/// The people the choice of tags is about, whether or not they get the mail: those who have the wanted tags and none
/// of the excluded ones (everybody without a tag).
fn structure(tags: &TagSet) -> String {
    let parts: Vec<String> = wanted_part(tags, has_tag)
        .into_iter()
        .chain(none_part(tags))
        .collect();
    if parts.is_empty() {
        "TRUE".into()
    } else {
        format!("({})", parts.join(" AND "))
    }
}

/// The newsletter of campaign `id` of this customer; a not yet saved draft belongs to the standard newsletter.
fn newsletter_of(id: u64) -> String {
    // nl-frei: building block for counts, callers hold `versand_gate` or `versand.bearbeiten` for all newsletters
    format!(
        "COALESCE((SELECT k.newsletter_id FROM campaigns k WHERE k.id = {id} AND k.mandant_id = c.mandant_id), \
         (SELECT s.id FROM newsletters s WHERE s.mandant_id = c.mandant_id AND s.standard = 1))"
    )
}

/// Maximum number of mails sent per minute, hour and day; 0 = no limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub per_minute: u32,
    pub per_hour: u32,
    pub per_day: u32,
}

/// Mails sent (or being sent) in the respective time window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SendCounts {
    pub minute: u64,
    pub hour: u64,
    pub day: u64,
}

impl Limits {
    /// Whether one more mail may be sent with these counters.
    pub fn allows(&self, c: &SendCounts) -> bool {
        let ok = |limit: u32, n: u64| limit == 0 || n < u64::from(limit);
        ok(self.per_minute, c.minute) && ok(self.per_hour, c.hour) && ok(self.per_day, c.day)
    }
}

/// Delay until the next attempt after the `attempt`-th failed attempt.
pub fn retry_delay(attempt: u32) -> Duration {
    match attempt {
        0 | 1 => Duration::minutes(1),
        2 => Duration::minutes(5),
        _ => Duration::minutes(30),
    }
}

/// How long the sends of a mail server rest after it stopped answering. Longer than [`wartepause`]: every new try
/// costs one recipient and holds the send loop for the whole send timeout.
pub fn silent_server_pause() -> Duration {
    Duration::minutes(15)
}

/// Interval at which a waiting send (blocked target, missing password) tries again. Waiting uses up no attempts and
/// never ends in an error by itself.
pub fn wartepause() -> Duration {
    Duration::minutes(2)
}

/// Start of `last_error` for a waiting delivery; by it the report recognises that the send is waiting.
const WARTET_VORSATZ: &str = "Wartet: ";

/// The reason of a waiting delivery without the prefix in `last_error`.
pub fn wartegrund(last_error: &str) -> String {
    last_error.trim_start_matches(WARTET_VORSATZ).to_string()
}

/// After this time a delivery in the intermediate status 'sending' counts as aborted (crash while sending). It is then
/// reported as failed and never sent again.
pub fn stale_after() -> Duration {
    Duration::minutes(10)
}

/// Settings of sending (sender and limits come from the newsletter's mail server).
#[derive(Debug, Clone)]
pub struct Settings {
    /// Maximum number of attempts per delivery for temporary errors.
    pub max_attempts: u32,
    pub public_url: String,
}

/// Contact, address, error text, noted group, bounced.
type FailedRow = (u64, String, Option<String>, Option<String>, bool);

/// Whether a failed delivery may be sent again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureGroup {
    /// The mail certainly did not arrive: refused for now, or the server could not be reached.
    NotDelivered,
    /// The server may have taken the mail: sent again only on request.
    Unclear,
    /// The address does not work: never sent again.
    Dead,
}

impl FailureGroup {
    fn as_str(self) -> &'static str {
        match self {
            FailureGroup::NotDelivered => "not_delivered",
            FailureGroup::Unclear => "unclear",
            FailureGroup::Dead => "dead",
        }
    }

    /// The group of a failed delivery. Deliveries from before the group was noted count as not delivered only when
    /// the stored text says so beyond doubt; everything else is unclear.
    fn of(stored: Option<&str>, bounced: bool, error: &str) -> FailureGroup {
        if bounced {
            return FailureGroup::Dead;
        }
        match stored {
            Some("not_delivered") => FailureGroup::NotDelivered,
            Some("dead") => FailureGroup::Dead,
            Some(_) => FailureGroup::Unclear,
            None => {
                let e = error.to_ascii_lowercase();
                if e.starts_with("empfänger ungültig") || e.contains("permanent error (") {
                    FailureGroup::Dead
                } else if e.contains("transient error (") || e.contains("connection error") {
                    FailureGroup::NotDelivered
                } else {
                    FailureGroup::Unclear
                }
            }
        }
    }
}

/// Permanently failed delivery.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FailedDelivery {
    pub contact_id: u64,
    pub email: String,
    pub error: String,
    pub group: FailureGroup,
}

impl Report {
    /// The failed addresses of one group.
    pub fn failed_in(&self, group: FailureGroup) -> Vec<&str> {
        self.failed
            .iter()
            .filter(|f| f.group == group)
            .map(|f| f.email.as_str())
            .collect()
    }
}

/// Report of a newsletter.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, Default)]
pub struct Report {
    pub status: String,
    pub total: u64,
    pub sent: u64,
    /// Still waiting (including currently in progress).
    pub pending: u64,
    /// Skipped because the contact has unsubscribed in the meantime.
    pub skipped: u64,
    pub failed: Vec<FailedDelivery>,
    /// Failed recipients deleted since: no longer listed, still part of the numbers.
    pub failed_deleted: u64,
    /// Reason if the send is waiting for someone (blocked target, missing password); otherwise empty.
    pub wartet: Option<String>,
    /// The outgoing server cannot be reached and the send keeps retrying: the reason.
    pub outage: Option<&'static str>,
    /// Why the system paused the send; empty if a person paused it.
    pub pause_note: Option<&'static str>,
    /// When the text was last changed after the release, and how many already had the mail by then.
    pub changed_at: Option<NaiveDateTime>,
    pub sent_before_change: u64,
    /// The changed text has not been released yet: resuming needs a new test mail and its code.
    pub release_pending: bool,
}

/// Who gets mail from a campaign with these tags (all of the first bucket, one of the second, none of the third) on
/// `newsletter` (an SQL expression): subscribed people with an active subscription to the newsletter, of them those who
/// have the tags. A signup through a form with a tag is a subscription, so nobody is reached without one; never
/// permanently excluded addresses. Count, preview, list and release all use this one condition.
// nl-frei: building block for count, list and release, with a person only after `versand_gate` or `versand_pruefen`
fn audience_condition(tags: &TagSet, newsletter: &str) -> String {
    if tags.is_empty() {
        subscriber(newsletter)
    } else {
        reached(tags, newsletter)
    }
}

/// The tags of the campaign; none while it goes to all subscribers.
fn campaign_tag_set(c: &Campaign) -> TagSet {
    if c.tag_id.is_none() {
        return TagSet::default();
    }
    c.tag_set()
}

/// Who gets mail when campaign `k` is released.
// nl-frei: building block for count and release, with a person only after `versand_gate` or `versand_pruefen`
fn recipient_condition(c: &Campaign) -> String {
    audience_condition(&campaign_tag_set(c), "k.newsletter_id")
}

/// For the list of people (`c`): who of the customer gets campaign `c` (`excluded` false), or is left out of it.
/// A campaign that was released is judged by its mails: whoever got one is in.
// nl-frei: building block for the recipient list, the caller has checked the send against the scope
pub fn audience_filter(c: &Campaign, excluded: bool) -> String {
    let (included, universe) = if c.status == "draft" {
        let tags = campaign_tag_set(c);
        let newsletter = newsletter_of(c.id);
        (audience_condition(&tags, &newsletter), structure(&tags))
    } else {
        // nl-frei: building block for the recipient list, the caller holds `versand_gate` or `versand_pruefen`
        (
            format!(
                "EXISTS (SELECT 1 FROM deliveries d WHERE d.campaign_id = {} AND d.contact_id = c.id)",
                c.id
            ),
            "TRUE".to_string(),
        )
    };
    if excluded {
        format!("({universe} AND NOT {included})")
    } else {
        format!("({included})")
    }
}

// nl-frei: building block for `list_campaigns` (inserts the scope) and `campaign`
// after `versand_gate`/`versand_pruefen`
const SELECT_CAMPAIGN: &str = "SELECT id, mandant_id, subject, body_text, body_html, status, created_at, approved_at, finished_at, mailserver_id, scheduled_at, tag_id, tag_match_all \
                               FROM campaigns WHERE mandant_id = ? AND id = ?";

/// After this many wrong approval codes the code no longer counts.
pub const MAX_CODE_FEHLVERSUCHE: u32 = 5;
/// Tested version, code and wrong entries of the last test mail of a send.
type TestedState = (Option<String>, Option<String>, u32);

const CODE_VERBRAUCHT: &str = "Der Code wurde zu oft falsch eingegeben und gilt nicht mehr. \
     Bitte eine neue Test-Mail senden; sie enthält einen neuen Code.";

fn short(e: &str) -> String {
    e.chars().take(1000).collect()
}

/// A draft as [`Store::delete_drafts`] names it.
#[derive(Debug, serde::Serialize)]
pub struct DraftRef {
    pub id: u64,
    pub subject: String,
}

/// What deleting a choice of drafts did.
#[derive(Debug, Default, serde::Serialize)]
pub struct DraftDeletion {
    /// Deleted; without confirmation the ones that would be deleted.
    pub drafts: Vec<DraftRef>,
    /// Released, running or sent in the meantime or before: never deleted.
    pub skipped: Vec<DraftRef>,
    /// Drafts to a tag without the right for all newsletters. If there is one, nothing is deleted.
    pub forbidden: Vec<DraftRef>,
    /// Gone already, or not within the person's reach.
    pub missing: usize,
}

impl DraftDeletion {
    /// Why nothing happened, if a draft to a tag is among them.
    pub fn refusal(&self) -> Option<String> {
        let subject = &self.forbidden.first()?.subject;
        Some(format!(
            "„{subject}“ geht an einen Tag. Löschen darf den Entwurf nur, wer das Recht zum Bearbeiten für alle \
             Newsletter hat. Es wurde nichts gelöscht."
        ))
    }
}

impl Report {
    /// Everybody the send did not reach, listed or deleted since.
    pub fn failed_count(&self) -> u64 {
        self.failed.len() as u64 + self.failed_deleted
    }
}

impl Store {
    /// The one place that deletes drafts, for one or several, from the administration and the assistant. Only drafts
    /// go; `umfang` is where the person may edit. Without `confirm` nothing happens. `actor` is who and which way, for
    /// the audit log, which keeps the subject because the draft is gone afterwards.
    pub async fn delete_drafts(
        &self,
        ids: &[u64],
        umfang: &Scope,
        confirm: bool,
        actor: (Option<u64>, &str),
        now: DateTime<Utc>,
    ) -> Result<DraftDeletion, StoreError> {
        let mut out = DraftDeletion::default();
        let mut found = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for &id in ids.iter().filter(|&&id| seen.insert(id)) {
            if !crate::permissions::campaign_in_scope(self, id, umfang).await? {
                out.missing += 1;
                continue;
            }
            let c = self.campaign(id).await?;
            let draft = DraftRef {
                id,
                subject: c.subject,
            };
            if c.status != "draft" {
                out.skipped.push(draft);
            } else if c.tag_id.is_some() && *umfang != Scope::All {
                out.forbidden.push(draft);
            } else {
                found.push(draft);
            }
        }
        if !confirm || !out.forbidden.is_empty() {
            out.drafts = found;
            return Ok(out);
        }
        let mut tx = self.pool().begin().await?;
        for draft in found {
            // nl-frei: checked above against `Scope::campaigns_sql` (campaign_in_scope)
            let gone = sqlx::query(
                "DELETE FROM campaigns WHERE id = ? AND mandant_id = ? AND status = 'draft'",
            )
            .bind(draft.id)
            .bind(self.mandant())
            .execute(&mut *tx)
            .await?;
            // Released between reading and deleting.
            if gone.rows_affected() == 0 {
                out.skipped.push(draft);
                continue;
            }
            crate::benutzer::protokollieren(
                &mut *tx,
                self.mandant(),
                actor.0,
                actor.1,
                "campaign.delete",
                ("campaign", Some(draft.id)),
                &format!("„{}“", draft.subject),
                now,
            )
            .await?;
            out.drafts.push(draft);
        }
        tx.commit().await?;
        Ok(out)
    }

    /// Creates a draft in the customer's standard newsletter (command line) and returns its ID.
    pub async fn create_campaign(
        &self,
        subject: &str,
        text: &str,
        html: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<u64, StoreError> {
        let standard: u64 =
            sqlx::query_scalar("SELECT id FROM newsletters WHERE mandant_id = ? AND standard = 1")
                .bind(self.mandant())
                .fetch_one(self.pool())
                .await?;
        self.create_campaign_fuer(subject, text, html, standard, now)
            .await
    }

    /// Creates a newsletter draft for a newsletter of this customer and returns its ID.
    pub async fn create_campaign_fuer(
        &self,
        subject: &str,
        text: &str,
        html: Option<&str>,
        newsletter: u64,
        now: DateTime<Utc>,
    ) -> Result<u64, StoreError> {
        check_subject(subject)?;
        // Default: the default mail server (concept Mandanten, section 7).
        // nl-frei: creation: the caller has chosen the newsletter in scope via `target_newsletter`
        let r = sqlx::query(
            "INSERT INTO campaigns (mandant_id, subject, body_text, body_html, status, created_at, mailserver_id, newsletter_id) \
             SELECT ?, ?, ?, ?, 'draft', ?, (SELECT id FROM customer_mailservers WHERE customer_id = ? AND is_default), n.id \
             FROM newsletters n WHERE n.id = ? AND n.mandant_id = ?",
        )
        .bind(self.mandant())
        .bind(subject)
        .bind(text)
        .bind(html)
        .bind(millis(now))
        .bind(self.mandant())
        .bind(newsletter)
        .bind(self.mandant())
        .execute(self.pool())
        .await?;
        if r.rows_affected() == 0 {
            return Err(StoreError::NotFound);
        }
        Ok(r.last_insert_id())
    }

    /// Sets the audience of a draft: tags of this customer in three buckets, or none for the subscribers.
    pub async fn set_campaign_tags(&self, id: u64, tags: &TagSet) -> Result<(), StoreError> {
        let c = self.campaign(id).await?;
        let tags = tags
            .clone()
            .checked()
            .map_err(|m| StoreError::State(m.into()))?;
        for t in tags.ids() {
            self.tag(t).await?;
        }
        if c.status != "draft" {
            return Err(StoreError::State("nur Entwürfe lassen sich ändern".into()));
        }
        // One tag of "at least one" stays in the column as before; everything else is listed in `campaign_tags`.
        let column = match (
            tags.is_empty(),
            tags.any.as_slice(),
            tags.all.len() + tags.none.len(),
        ) {
            (true, _, _) => None,
            (_, [one], 0) => Some(*one),
            _ => Some(0),
        };
        let listed = column == Some(0);
        let mut tx = self.pool().begin().await?;
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        let changed = sqlx::query(
            "UPDATE campaigns SET tag_id = ?, tag_match_all = ? WHERE id = ? AND status = 'draft'",
        )
        .bind(column)
        .bind(tags.all.len() > 1 && tags.is_plain())
        .bind(id)
        .execute(&mut *tx)
        .await?;
        // Released in the meantime: the selection of a released campaign stays as it was.
        // nl-frei: same campaign as above, checked by the caller (`versand_gate`, `versand_pruefen`)
        let still_draft = changed.rows_affected() > 0
            || sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM campaigns WHERE id = ? AND status = 'draft'",
            )
            .bind(id)
            .fetch_one(&mut *tx)
            .await?
                > 0;
        if !still_draft {
            return Err(StoreError::State("nur Entwürfe lassen sich ändern".into()));
        }
        sqlx::query("DELETE FROM campaign_tags WHERE campaign_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        if listed {
            for (bucket, ids) in [("all", &tags.all), ("any", &tags.any), ("none", &tags.none)] {
                for t in ids {
                    sqlx::query(
                        "INSERT INTO campaign_tags (campaign_id, tag_id, bucket) VALUES (?, ?, ?)",
                    )
                    .bind(id)
                    .bind(t)
                    .bind(bucket)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }
        tx.commit().await?;
        Ok(())
    }

    /// A new draft with the content and audience of `id`, for example to send something again that already went
    /// out. The mail server stays if the customer may still use it, otherwise the default.
    pub async fn copy_campaign(&self, id: u64, now: DateTime<Utc>) -> Result<u64, StoreError> {
        let mut tx = self.pool().begin().await?;
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        let r = sqlx::query(
            "INSERT INTO campaigns (mandant_id, subject, body_text, body_html, blocks, text_manual, status, created_at, \
             newsletter_id, tag_id, tag_match_all, mailserver_id) \
             SELECT k.mandant_id, k.subject, k.body_text, k.body_html, k.blocks, k.text_manual, 'draft', ?, \
             k.newsletter_id, k.tag_id, k.tag_match_all, COALESCE( \
               (SELECT m.id FROM customer_mailservers m WHERE m.customer_id = k.mandant_id AND m.id = k.mailserver_id), \
               (SELECT m.id FROM customer_mailservers m WHERE m.customer_id = k.mandant_id AND m.is_default)) \
             FROM campaigns k WHERE k.id = ? AND k.mandant_id = ?",
        )
        .bind(millis(now))
        .bind(id)
        .bind(self.mandant())
        .execute(&mut *tx)
        .await?;
        if r.rows_affected() == 0 {
            return Err(StoreError::NotFound);
        }
        let copy = r.last_insert_id();
        // nl-frei: same campaign as above, checked by the caller
        sqlx::query("INSERT INTO campaign_tags (campaign_id, tag_id, bucket) SELECT ?, tag_id, bucket FROM campaign_tags WHERE campaign_id = ?")
            .bind(copy)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(copy)
    }

    /// Changes a draft or a paused send. A changed text of a paused send needs a new test mail and its code before
    /// it goes on ([`Store::resume_campaign`]).
    pub async fn update_campaign(
        &self,
        id: u64,
        subject: &str,
        text: &str,
        html: Option<&str>,
    ) -> Result<(), StoreError> {
        self.update_campaign_if_unchanged(id, subject, text, html, None)
            .await
            .map(drop)
    }

    /// Like [`Store::update_campaign`], but with `seen` only while the content is still the one of `seen`:
    /// `Ok(false)` means somebody else changed it in the meantime and nothing was written.
    pub async fn update_campaign_if_unchanged(
        &self,
        id: u64,
        subject: &str,
        text: &str,
        html: Option<&str>,
        seen: Option<&Campaign>,
    ) -> Result<bool, StoreError> {
        check_subject(subject)?;
        // The flags first: MariaDB assigns from left to right. `BINARY`: a changed capital letter counts too.
        let changed = "status = 'paused' AND NOT (BINARY subject <=> BINARY ? AND BINARY body_text <=> BINARY ? \
                       AND BINARY body_html <=> BINARY ?)";
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        let r = sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE campaigns SET release_pending = IF({changed}, TRUE, release_pending), \
             text_changed_at = IF({changed}, UTC_TIMESTAMP(3), text_changed_at), \
             subject = ?, body_text = ?, body_html = ? \
             WHERE id = ? AND mandant_id = ? AND status IN ('draft', 'paused') AND (? OR (BINARY subject <=> BINARY ? \
             AND BINARY body_text <=> BINARY ? AND BINARY body_html <=> BINARY ?))"
        )))
        .bind(subject)
        .bind(text)
        .bind(html)
        .bind(subject)
        .bind(text)
        .bind(html)
        .bind(subject)
        .bind(text)
        .bind(html)
        .bind(id)
        .bind(self.mandant())
        .bind(seen.is_none())
        .bind(seen.map(|c| &c.subject))
        .bind(seen.map(|c| &c.body_text))
        .bind(seen.and_then(|c| c.body_html.as_ref()))
        .execute(self.pool())
        .await?;
        if r.rows_affected() == 0 {
            let status = self.campaign(id).await?.status;
            if seen.is_some() && (status == "draft" || status == "paused") {
                return Ok(false);
            }
            return Err(StoreError::State(
                "Nur Entwürfe und angehaltene Versände lassen sich ändern.".into(),
            ));
        }
        Ok(true)
    }

    /// Notes who changed the draft last and when, for "saved … ago by …".
    pub async fn mark_edited(
        &self,
        id: u64,
        by: Option<u64>,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        // nl-frei: the caller saved this draft after `versand_gate`, the note only follows that save
        sqlx::query(
            "UPDATE campaigns SET edited_at = ?, edited_by = ? WHERE id = ? AND mandant_id = ?",
        )
        .bind(millis(now))
        .bind(by)
        .bind(id)
        .bind(self.mandant())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// When the draft was changed last and by whom (name of the person, if it was one). `None` for drafts
    /// nobody has changed since this is recorded.
    pub async fn last_edit(
        &self,
        id: u64,
    ) -> Result<Option<(NaiveDateTime, Option<String>)>, StoreError> {
        // nl-frei: the caller read the draft after `versand_gate`; this adds who saved last
        let row: Option<(Option<NaiveDateTime>, Option<String>)> = sqlx::query_as(
            "SELECT c.edited_at, u.name FROM campaigns c LEFT JOIN users u ON u.id = c.edited_by \
             WHERE c.id = ? AND c.mandant_id = ?",
        )
        .bind(id)
        .bind(self.mandant())
        .fetch_optional(self.pool())
        .await?;
        Ok(row.and_then(|(at, by)| at.map(|at| (at, by))))
    }

    pub async fn campaign(&self, id: u64) -> Result<Campaign, StoreError> {
        let mut c = sqlx::query_as::<_, Campaign>(sqlx::AssertSqlSafe(SELECT_CAMPAIGN))
            .bind(self.mandant())
            .bind(id)
            .fetch_optional(self.pool())
            .await?
            .ok_or(StoreError::NotFound)?;
        load_tags(&mut *self.pool().acquire().await?, &mut c).await?;
        Ok(c)
    }

    /// Approves a draft: creates exactly one delivery for every subscribed contact and returns their number. If the
    /// newsletter is already approved, another call changes nothing (0). Without an approval code, therefore only for
    /// tests; the program approves via [`Store::approve_tested_campaign`].
    #[cfg(any(test, feature = "testhilfen"))]
    pub async fn approve_campaign(&self, id: u64, now: DateTime<Utc>) -> Result<u64, StoreError> {
        let mut tx = self.pool().begin().await?;
        let c = lock_campaign(&mut tx, self.mandant(), id).await?;
        if c.status != "draft" {
            return Ok(0);
        }
        let n = approve_locked(&mut tx, &c, now, None).await?;
        tx.commit().await?;
        Ok(n)
    }

    /// Remembers the version about to be sent as a test mail, with a new random approval code, and returns the code.
    pub async fn mark_tested(&self, c: &Campaign) -> Result<String, StoreError> {
        use rand::Rng;
        let code = format!("{:06}", rand::rng().random_range(0..1_000_000));
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        sqlx::query(
            "UPDATE campaigns SET tested_hash = ?, test_code = ?, test_code_fails = 0 WHERE id = ?",
        )
        .bind(fingerprint(c))
        .bind(&code)
        .bind(c.id)
        .execute(self.pool())
        .await?;
        Ok(code)
    }

    /// What [`Store::mark_tested`] overwrites: the last test mail that went out.
    async fn tested_state(&self, id: u64) -> Result<TestedState, StoreError> {
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        Ok(sqlx::query_as(
            "SELECT tested_hash, test_code, test_code_fails FROM campaigns WHERE id = ?",
        )
        .bind(id)
        .fetch_one(self.pool())
        .await?)
    }

    /// The test mail with `code` did not go out: the state before it applies again. Not if a later test mail has
    /// replaced the code meanwhile.
    async fn restore_tested(
        &self,
        id: u64,
        code: &str,
        (hash, old_code, fails): TestedState,
    ) -> Result<(), StoreError> {
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        sqlx::query(
            "UPDATE campaigns SET tested_hash = ?, test_code = ?, test_code_fails = ? \
             WHERE id = ? AND test_code = ?",
        )
        .bind(hash)
        .bind(old_code)
        .bind(fails)
        .bind(id)
        .bind(code)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Approval only for exactly the last tested version: `freigabe_code` must be the code from the last test mail, and
    /// the content must not have changed since. Returns the number of deliveries. A second approval is an error.
    pub async fn approve_tested_campaign(
        &self,
        id: u64,
        freigabe_code: &str,
        now: DateTime<Utc>,
        send_at: Option<DateTime<Utc>>,
    ) -> Result<u64, StoreError> {
        check_send_time(send_at, now)?;
        let mut tx = self.pool().begin().await?;
        let c = lock_campaign(&mut tx, self.mandant(), id).await?;
        if c.status != "draft" {
            return Err(StoreError::State(format!(
                "Newsletter {id} ist schon freigegeben ({}).",
                zustand(&c.status)
            )));
        }
        let mut tx = check_release_code(tx, &c, freigabe_code).await?;
        let n = approve_locked(&mut tx, &c, now, send_at).await?;
        tx.commit().await?;
        Ok(n)
    }

    /// Moves a planned send to another time; `None` = now. Text and recipients stay, so no new code.
    pub async fn reschedule_send(
        &self,
        id: u64,
        send_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        check_send_time(send_at, now)?;
        let mut tx = self.pool().begin().await?;
        lock_planned(&mut tx, self.mandant(), id, now).await?;
        // nl-frei: send level: the caller checked the send (`versand_gate`, `versand_pruefen`)
        sqlx::query("UPDATE campaigns SET scheduled_at = ? WHERE id = ?")
            .bind(send_at.map(millis))
            .bind(id)
            .execute(&mut *tx)
            .await?;
        // nl-frei: send level: the caller checked the send (`versand_gate`, `versand_pruefen`)
        sqlx::query("UPDATE deliveries SET next_attempt_at = ? WHERE campaign_id = ?")
            .bind(millis(send_at.unwrap_or(now)))
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Cancels a planned send: nothing has gone out, the newsletter is a draft again and needs a new test mail.
    pub async fn cancel_send(&self, id: u64, now: DateTime<Utc>) -> Result<(), StoreError> {
        let mut tx = self.pool().begin().await?;
        lock_planned(&mut tx, self.mandant(), id, now).await?;
        // nl-frei: send level: the caller checked the send (`versand_gate`, `versand_pruefen`)
        sqlx::query("DELETE FROM deliveries WHERE campaign_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        // nl-frei: send level: the caller checked the send (`versand_gate`, `versand_pruefen`)
        sqlx::query(
            "UPDATE campaigns SET status = 'draft', approved_at = NULL, scheduled_at = NULL, tested_hash = NULL, \
             test_code = NULL, test_code_fails = 0, approved_config = NULL, server_label = NULL, \
             mailserver_id = NULL, pause_reason = NULL, release_pending = FALSE WHERE id = ?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// How many of those the campaign reached have unsubscribed since. The caller has checked access to `id`.
    pub async fn unsubscribed_after(&self, id: u64) -> Result<u64, StoreError> {
        // nl-frei: `versand.lesen`, checked by the caller
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM deliveries d JOIN contacts c ON c.id = d.contact_id \
             WHERE d.campaign_id = ? AND d.status = 'sent' AND c.status = 'unsubscribed' \
             AND c.unsubscribed_at >= d.sent_at",
        )
        .bind(id)
        .fetch_one(self.pool())
        .await?;
        Ok(n as u64)
    }

    /// Number of recipients the send `id` would get now on approval (only those of its newsletter).
    pub async fn count_empfaenger(&self, id: u64) -> Result<u64, StoreError> {
        let c = self.campaign(id).await?;
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT COUNT(*) FROM contacts c JOIN campaigns k ON k.mandant_id = c.mandant_id \
             WHERE k.id = ? AND k.mandant_id = ? AND {}",
            recipient_condition(&c)
        )))
        .bind(id)
        .bind(self.mandant())
        .fetch_one(self.pool())
        .await?;
        Ok(n as u64)
    }

    /// Who gets the campaign now and who is left out, with the reasons: the same condition the release uses.
    pub async fn audience(&self, c: &Campaign) -> Result<Audience, StoreError> {
        self.tag_counts(&campaign_tag_set(c), Some(c.id)).await
    }

    /// The addresses of the first `limit` recipients of the draft `c`, within what the caller may read (`scope` is an
    /// SQL condition on `c`).
    pub async fn audience_sample(
        &self,
        c: &Campaign,
        scope: &str,
        limit: u32,
    ) -> Result<Vec<String>, StoreError> {
        // nl-frei: the caller checked the send; `scope` is `Scope::contacts_sql`
        Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT c.email FROM contacts c WHERE c.mandant_id = ? AND {scope} AND {} ORDER BY c.id LIMIT ?",
            audience_filter(c, false)
        )))
        .bind(self.mandant())
        .bind(limit)
        .fetch_all(self.pool())
        .await?)
    }

    /// Both numbers and the reasons for a selection of tags of this customer: of the saved campaign `id`, or of a not
    /// yet saved draft. No tag means everybody who subscribed.
    pub async fn tag_counts(&self, tags: &TagSet, id: Option<u64>) -> Result<Audience, StoreError> {
        let newsletter = newsletter_of(id.unwrap_or(0));
        let universe = structure(tags);
        // Without a wanted tag the newsletter's subscription decides alone, as without any tag.
        let by_tag = !tags.wanted().is_empty();
        let gone = |status: &str| {
            // nl-frei: counts only, the caller holds `versand_gate` or `versand_pruefen`
            format!(
                "(c.status = '{status}' OR EXISTS (SELECT 1 FROM abos ea \
                 WHERE ea.contact_id = c.id AND ea.newsletter_id = {newsletter} AND ea.status = '{status}'))"
            )
        };
        // nl-frei: counts only, after `versand_gate` or with `versand.bearbeiten` for all newsletters (tags are per customer)
        let rows: Vec<(String, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT CASE WHEN {} THEN 'recipient' WHEN c.status = 'cleaned' THEN 'undeliverable' \
                    WHEN {} THEN 'unsubscribed' WHEN {} THEN 'pending' ELSE 'not_subscribed' END AS part, COUNT(*) \
             FROM contacts c WHERE c.mandant_id = ? AND {universe} GROUP BY part",
            audience_condition(tags, &newsletter),
            gone("unsubscribed"),
            gone("pending"),
        )))
        .bind(self.mandant())
        .fetch_all(self.pool())
        .await?;
        let count = |part: &str| rows.iter().find(|r| r.0 == part).map_or(0, |r| r.1 as u64);
        let not_subscribed = if by_tag {
            "Newsletter nicht abonniert, Tag nur von Hand gesetzt"
        } else {
            "Newsletter nicht abonniert"
        };
        let excluded: Vec<Excluded> = [
            ("unsubscribed", capitalized(word("unsubscribed"))),
            ("pending", capitalized(word("pending"))),
            // This part counts the cleaned addresses.
            ("undeliverable", capitalized(word("cleaned"))),
            ("not_subscribed", not_subscribed.to_string()),
        ]
        .into_iter()
        .map(|(reason, label)| Excluded {
            reason,
            label,
            count: count(reason),
        })
        .filter(|e| e.count > 0)
        .collect();
        let without_proof = if !by_tag {
            0
        } else {
            excluded
                .iter()
                .filter(|e| e.reason != "undeliverable")
                .map(|e| e.count)
                .sum()
        };
        Ok(Audience {
            recipients: count("recipient"),
            without_proof,
            excluded,
        })
    }

    /// What the draft list shows beside the subject. A draft nobody has changed since that is recorded counts as
    /// changed when it was created, by nobody known.
    pub async fn draft_state(&self, c: &Campaign) -> Result<DraftState, StoreError> {
        // nl-frei: the caller got `c` from `list_campaigns`, so it is within the person's scope
        let tested: Option<String> =
            sqlx::query_scalar("SELECT tested_hash FROM campaigns WHERE id = ? AND mandant_id = ?")
                .bind(c.id)
                .bind(self.mandant())
                .fetch_one(self.pool())
                .await?;
        let (changed_at, changed_by) = match self.last_edit(c.id).await? {
            Some(edit) => edit,
            None => (c.created_at, None),
        };
        Ok(DraftState {
            recipients: self.audience(c).await?.recipients,
            tested: tested.as_deref() == Some(fingerprint(c).as_str()),
            changed_at,
            changed_by,
        })
    }

    /// The campaign as most readers of a test mail or preview get it. If anyone is reached only as a subscriber, the
    /// tags are just a filter and the footer is the newsletter's; a list of own entries only keeps the tag footer.
    pub async fn footer_view(&self, c: &Campaign) -> Result<Campaign, StoreError> {
        let mut view = c.clone();
        if c.tag_id.is_none() {
            return Ok(view);
        }
        let tags = c.tag_set();
        // nl-frei: a yes/no only, after `versand_gate` or with `versand.bearbeiten` for all newsletters
        let filtered: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT EXISTS (SELECT 1 FROM contacts c WHERE c.mandant_id = ? AND {} AND NOT {})",
            reached(&tags, &newsletter_of(c.id)),
            join_tags(&tags.wanted(), false, entered)
        )))
        .bind(self.mandant())
        .fetch_one(self.pool())
        .await?;
        if filtered != 0 {
            view.set_tags(vec![]);
        }
        Ok(view)
    }

    /// The last `limit` newsletters in the person's scope, newest first.
    pub async fn list_campaigns(
        &self,
        limit: u32,
        umfang: &Scope,
    ) -> Result<Vec<Campaign>, StoreError> {
        let mut list = sqlx::query_as::<_, Campaign>(sqlx::AssertSqlSafe(SELECT_CAMPAIGN.replace(
            "AND id = ?",
            &format!(
                "AND {} ORDER BY id DESC LIMIT ?",
                umfang.campaigns_sql("campaigns")
            ),
        )))
        .bind(self.mandant())
        .bind(limit)
        .fetch_all(self.pool())
        .await?;
        let mut connection = self.pool().acquire().await?;
        for c in &mut list {
            load_tags(&mut connection, c).await?;
        }
        Ok(list)
    }

    /// Numbers per send for the list: (recipients, delivered, failed, open), without a report per send.
    pub async fn zaehlung(
        &self,
        ids: &[u64],
    ) -> Result<std::collections::HashMap<u64, (u64, u64, u64, u64)>, StoreError> {
        let mut zahlen = std::collections::HashMap::new();
        if ids.is_empty() {
            return Ok(zahlen);
        }
        let liste = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        // nl-frei: the IDs come from `list_campaigns` and are thus already in the person's scope
        let rows: Vec<(u64, String, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT campaign_id, {state} AS state, COUNT(*) FROM deliveries d WHERE campaign_id IN ({liste}) \
             GROUP BY campaign_id, state",
            state = DELIVERY_STATE
        )))
        .fetch_all(self.pool())
        .await?;
        for (id, status, n) in rows {
            let z = zahlen.entry(id).or_insert((0, 0, 0, 0));
            let n = n as u64;
            z.0 += n;
            match status.as_str() {
                "sent" => z.1 += n,
                "failed" => z.2 += n,
                "pending" | "sending" => z.3 += n,
                _ => {}
            }
        }
        Ok(zahlen)
    }

    /// Pauses the send (only approved or running newsletters).
    pub async fn pause_campaign(&self, id: u64) -> Result<(), StoreError> {
        self.set_status(id, "paused", &["approved", "sending"])
            .await
    }

    /// Resumes a paused send. A text changed during the pause goes out only with the code from a test mail of
    /// exactly that version.
    pub async fn resume_campaign(&self, id: u64, code: Option<&str>) -> Result<(), StoreError> {
        let mut tx = self.pool().begin().await?;
        // Locked until the status changes: the text cannot change between the check and the resume.
        let c = lock_campaign(&mut tx, self.mandant(), id).await?;
        if c.status != "paused" {
            return Err(StoreError::State(format!(
                "Nicht möglich: Newsletter {id} ist {}.",
                zustand(&c.status)
            )));
        }
        // nl-frei: pause and resume after `versand_gate`/`versand_pruefen`
        let pending: bool =
            sqlx::query_scalar("SELECT release_pending FROM campaigns WHERE id = ?")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        if pending {
            tx = check_release_code(tx, &c, code.unwrap_or_default()).await?;
        }
        // Resuming is deliberate: the send goes on with the configuration as it is tested now.
        freeze_server(&mut tx, &c).await?;
        // nl-frei: pause and resume after `versand_gate`/`versand_pruefen`
        sqlx::query(
            "UPDATE campaigns SET status = IF(scheduled_at IS NOT NULL AND NOT EXISTS \
             (SELECT 1 FROM deliveries d WHERE d.campaign_id = campaigns.id AND d.status <> 'pending'), \
             'approved', 'sending'), release_pending = FALSE WHERE id = ?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Queues failed deliveries of a finished send again (card 8F648176): those that certainly did not arrive, the
    /// unclear ones only on request, dead addresses never. Returns how many wait again.
    async fn resend_unreached(
        &self,
        id: u64,
        include_unclear: bool,
        now: DateTime<Utc>,
    ) -> Result<u64, StoreError> {
        let mut tx = self.pool().begin().await?;
        // Locked until the status changes: a second request finds a running send and does nothing.
        let c = lock_campaign(&mut tx, self.mandant(), id).await?;
        if c.status != "done" {
            return Err(StoreError::State(format!(
                "Nicht möglich: Newsletter {id} ist {}.",
                zustand(&c.status)
            )));
        }
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        let untested: bool =
            sqlx::query_scalar("SELECT release_pending FROM campaigns WHERE id = ?")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        if untested {
            return Err(StoreError::State(
                "Der Text wurde geändert und nicht mit einer Test-Mail geprüft. Bitte stattdessen „Als neuen \
                 Entwurf übernehmen“."
                    .into(),
            ));
        }
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        let rows: Vec<(u64, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT d.id, d.failure_group, d.last_error FROM deliveries d JOIN contacts c ON c.id = d.contact_id \
             WHERE d.campaign_id = ? AND d.status = 'failed' AND d.bounced_at IS NULL FOR UPDATE",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        let ids: Vec<String> = rows
            .into_iter()
            .filter(|(_, group, error)| {
                match FailureGroup::of(group.as_deref(), false, error.as_deref().unwrap_or("")) {
                    FailureGroup::NotDelivered => true,
                    FailureGroup::Unclear => include_unclear,
                    FailureGroup::Dead => false,
                }
            })
            .map(|(delivery, ..)| delivery.to_string())
            .collect();
        if ids.is_empty() {
            return Err(StoreError::State(
                "Es gibt niemanden, an den dieser Newsletter noch einmal gesendet werden kann."
                    .into(),
            ));
        }
        sqlx::query(sqlx::AssertSqlSafe(format!(
            // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
            "UPDATE deliveries SET status = 'pending', attempts = 0, next_attempt_at = ?, last_error = NULL, \
             failure_group = NULL WHERE id IN ({})",
            ids.join(",")
        )))
        .bind(millis(now))
        .execute(&mut *tx)
        .await?;
        // Like „Fortsetzen“: the send goes on with the mail server configuration as it is tested now.
        freeze_server(&mut tx, &c).await?;
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        sqlx::query("UPDATE campaigns SET status = 'sending', finished_at = NULL WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(ids.len() as u64)
    }

    async fn set_status(&self, id: u64, to: &str, from: &[&str]) -> Result<(), StoreError> {
        let c = self.campaign(id).await?;
        if !from.contains(&c.status.as_str()) {
            return Err(StoreError::State(format!(
                "Nicht möglich: Newsletter {id} ist {}.",
                zustand(&c.status)
            )));
        }
        // In one step against all allowed states: if the send is just changing from „freigegeben“ to „im Versand“,
        // pausing still takes effect.
        // `from` has one or two entries; with one it appears twice in the list.
        // nl-frei: pause and resume after `versand_gate`/`versand_pruefen`, otherwise the send loop
        let r = sqlx::query("UPDATE campaigns SET status = ? WHERE id = ? AND status IN (?, ?)")
            .bind(to)
            .bind(id)
            .bind(from[0])
            .bind(from[from.len() - 1])
            .execute(self.pool())
            .await?;
        if r.rows_affected() == 0 {
            let jetzt = self.campaign(id).await?;
            return Err(StoreError::State(format!(
                "Nicht möglich: Newsletter {id} ist {}.",
                zustand(&jetzt.status)
            )));
        }
        Ok(())
    }

    /// Wakes waiting deliveries of this customer (blocked target, missing password) after a change that can move them
    /// on: they try within a few seconds, not only after the waiting pause. The short delay gives other instances time
    /// to read the change. The note „Wartet“ is cleared, so that send page and overview do not keep reporting a wait
    /// while the send is running; if a delivery waits again, the next attempt sets it again.
    pub async fn wartende_wecken(&self, now: DateTime<Utc>) -> Result<u64, StoreError> {
        let bis = millis(now + Duration::seconds(3));
        // nl-frei: customer level: wakes after a mail server change (`mailserver.verwalten`), returns only a number
        let r = sqlx::query(
            "UPDATE deliveries d JOIN campaigns c ON c.id = d.campaign_id \
             SET d.next_attempt_at = LEAST(d.next_attempt_at, ?), d.last_error = NULL \
             WHERE c.mandant_id = ? AND d.status = 'pending' AND d.last_error LIKE 'Wartet: %'",
        )
        .bind(bis)
        .bind(self.mandant())
        .execute(self.pool())
        .await?;
        Ok(r.rows_affected())
    }

    /// Like `wartende_wecken`, for all customers (operator's switch).
    pub async fn wartende_aller_wecken(&self, now: DateTime<Utc>) -> Result<u64, StoreError> {
        let bis = millis(now + Duration::seconds(3));
        // nl-frei: Systemlauf: operator's switch, returns only a number
        let r = sqlx::query(
            "UPDATE deliveries SET next_attempt_at = LEAST(next_attempt_at, ?), last_error = NULL \
             WHERE status = 'pending' AND last_error LIKE 'Wartet: %'",
        )
        .bind(bis)
        .execute(self.pool())
        .await?;
        Ok(r.rows_affected())
    }

    /// Report: numbers per state and the permanently failed deliveries with error text.
    pub async fn report(&self, id: u64) -> Result<Report, StoreError> {
        let c = self.campaign(id).await?;
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        let rows: Vec<(String, i64)> = sqlx::query_as(
            "SELECT IF(bounced_at IS NULL, status, 'failed') AS state, COUNT(*) FROM deliveries \
             WHERE campaign_id = ? GROUP BY state",
        )
        .bind(id)
        .fetch_all(self.pool())
        .await?;
        let mut r = Report {
            status: c.status,
            ..Report::default()
        };
        for (st, n) in rows {
            let n = n as u64;
            r.total += n;
            match st.as_str() {
                "sent" => r.sent += n,
                "pending" | "sending" => r.pending += n,
                "skipped" => r.skipped += n,
                "failed" => r.failed_deleted += n,
                _ => {}
            }
        }
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        let failed: Vec<FailedRow> = sqlx::query_as(
            "SELECT c.id, c.email, IF(d.bounced_at IS NULL, d.last_error, d.bounce_detail), d.failure_group, \
             d.bounced_at IS NOT NULL \
             FROM deliveries d JOIN contacts c ON c.id = d.contact_id \
             WHERE d.campaign_id = ? AND (d.status = 'failed' OR d.bounced_at IS NOT NULL) ORDER BY d.id",
        )
        .bind(id)
        .fetch_all(self.pool())
        .await?;
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        let wartet: Option<String> = sqlx::query_scalar(
            "SELECT last_error FROM deliveries WHERE campaign_id = ? AND status = 'pending' \
             AND last_error LIKE 'Wartet: %' ORDER BY id LIMIT 1",
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?;
        r.wartet = wartet.map(|t| wartegrund(&t));
        // Attempted, not sent, not waiting for the operator: the outgoing server itself may be down.
        // nl-frei: send checked by the caller (`versand_gate`, `versand_pruefen`)
        let retrying: Option<String> = sqlx::query_scalar(
            "SELECT last_error FROM deliveries WHERE campaign_id = ? AND status = 'pending' AND attempts > 0 \
             AND last_error IS NOT NULL AND last_error NOT LIKE 'Wartet: %' ORDER BY id LIMIT 1",
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?;
        r.outage = retrying
            .map(|t| grund_einfach(&t))
            .filter(|g| is_server_outage(g));
        if r.status == "paused" {
            // nl-frei: send checked by the caller (`versand_gate`, `versand_pruefen`)
            let pause: Option<String> =
                sqlx::query_scalar("SELECT pause_reason FROM campaigns WHERE id = ?")
                    .bind(id)
                    .fetch_one(self.pool())
                    .await?;
            r.pause_note = (pause.as_deref() == Some("mail_server_changed")).then_some(
                "Der Betreiber hat den Mailserver umgestellt und die neuen Angaben mit einer Test-Mail \
                 geprüft. Mit „Fortsetzen“ geht der Rest darüber hinaus.",
            );
        }
        // nl-frei: send checked by the caller (`versand_gate`, `versand_pruefen`)
        let (changed_at, release_pending, before): (Option<NaiveDateTime>, bool, i64) = sqlx::query_as(
            "SELECT k.text_changed_at, k.release_pending, (SELECT COUNT(*) FROM deliveries d \
             WHERE d.campaign_id = k.id AND d.sent_at < k.text_changed_at) FROM campaigns k WHERE k.id = ?",
        )
        .bind(id)
        .fetch_one(self.pool())
        .await?;
        r.changed_at = changed_at;
        r.release_pending = release_pending;
        r.sent_before_change = before as u64;
        r.failed_deleted = r.failed_deleted.saturating_sub(failed.len() as u64);
        r.failed = failed
            .into_iter()
            .map(|(contact_id, email, error, group, bounced)| {
                let error = error.unwrap_or_default();
                FailedDelivery {
                    contact_id,
                    email,
                    group: FailureGroup::of(group.as_deref(), bounced, &error),
                    error,
                }
            })
            .collect();
        Ok(r)
    }
}

/// Lets a release through only with the code from the last test mail of exactly this version of `c`. A wrong code
/// is counted and committed even though the release fails: otherwise the six digits could be tried out freely.
async fn check_release_code(
    mut tx: sqlx::Transaction<'static, sqlx::MySql>,
    c: &Campaign,
    code: &str,
) -> Result<sqlx::Transaction<'static, sqlx::MySql>, StoreError> {
    // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
    let (tested, test_code, fails): (Option<String>, Option<String>, u32) = sqlx::query_as(
        "SELECT tested_hash, test_code, test_code_fails FROM campaigns WHERE id = ?",
    )
    .bind(c.id)
    .fetch_one(&mut *tx)
    .await?;
    if tested.as_deref() != Some(fingerprint(c).as_str()) {
        return Err(StoreError::State(
            "Die aktuelle Fassung wurde noch nicht als Test-Mail verschickt. Erst eine Test-Mail senden; \
             der Code steht in der Test-Mail."
                .into(),
        ));
    }
    let eingabe: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let Some(test_code) = test_code.filter(|_| fails < MAX_CODE_FEHLVERSUCHE) else {
        return Err(StoreError::State(CODE_VERBRAUCHT.into()));
    };
    if eingabe.is_empty() {
        return Err(StoreError::State(
            "Bitte den Code aus der letzten Test-Mail angeben.".into(),
        ));
    }
    if test_code != eingabe {
        let fails = fails + 1;
        // nl-frei: send level: the caller checked the send against the scope (`versand_gate`, `versand_pruefen`)
        sqlx::query("UPDATE campaigns SET test_code_fails = ? WHERE id = ?")
            .bind(fails)
            .bind(c.id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        let noch = MAX_CODE_FEHLVERSUCHE - fails;
        return Err(StoreError::State(if noch == 0 {
            CODE_VERBRAUCHT.into()
        } else {
            format!(
                "Der Code passt nicht. Er steht oben in der letzten Test-Mail. \
                 Noch {noch} {} möglich.",
                if noch == 1 { "Versuch" } else { "Versuche" }
            )
        }));
    }
    Ok(tx)
}

pub const ALREADY_STARTED: &str = "Der Versand hat schon begonnen. Zeit ändern und Abbrechen gehen nicht \
                                   mehr. Mit „Anhalten“ stoppen Sie den Rest.";
const ALREADY_FINISHED: &str =
    "Der Versand ist schon abgeschlossen. Zeit ändern und Abbrechen gehen nicht mehr.";
const ALREADY_PAUSED: &str =
    "Der Versand ist angehalten. Zeit ändern und Abbrechen gehen nicht mehr.";

fn check_send_time(send_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Result<(), StoreError> {
    match send_at {
        Some(at) if at <= now => Err(StoreError::State(
            "Diese Zeit ist schon vorbei. Bitte eine spätere wählen.".into(),
        )),
        _ => Ok(()),
    }
}

/// Locks a send that is planned and has not started: the send loop skips it meanwhile.
async fn lock_planned(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    mandant: u64,
    id: u64,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let c = lock_campaign(tx, mandant, id).await?;
    if c.status == "draft" {
        return Err(StoreError::State(
            "Für diesen Newsletter ist kein Versand geplant.".into(),
        ));
    }
    if c.planned(now).is_none() {
        // Name only what is still possible.
        let message = match c.status.as_str() {
            "done" => ALREADY_FINISHED,
            "paused" => ALREADY_PAUSED,
            _ => ALREADY_STARTED,
        };
        return Err(StoreError::State(message.into()));
    }
    Ok(())
}

async fn lock_campaign(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    mandant: u64,
    id: u64,
) -> Result<Campaign, StoreError> {
    let mut c =
        sqlx::query_as::<_, Campaign>(sqlx::AssertSqlSafe(format!("{SELECT_CAMPAIGN} FOR UPDATE")))
            .bind(mandant)
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StoreError::NotFound)?;
    load_tags(tx, &mut c).await?;
    Ok(c)
}

async fn load_tags(
    connection: &mut sqlx::MySqlConnection,
    c: &mut Campaign,
) -> Result<(), StoreError> {
    // A tag that was merged into another one is found by its successor (`moved_tags`).
    c.tags = match c.tag_id {
        None => vec![],
        Some(0) => {
            sqlx::query_as(
                "SELECT s.tag_id AS id, COALESCE(t.name, (SELECT n.name FROM moved_tags m JOIN tags n \
                 ON n.id = m.new_tag_id WHERE m.old_tag_id = s.tag_id LIMIT 1)) AS name, s.bucket \
                 FROM campaign_tags s LEFT JOIN tags t ON t.id = s.tag_id \
                 WHERE s.campaign_id = ? ORDER BY FIELD(s.bucket, 'all', 'any', 'none'), name IS NULL, name, s.tag_id",
            )
            .bind(c.id)
            .fetch_all(&mut *connection)
            .await?
        }
        Some(one) => vec![CampaignTag {
            id: one,
            bucket: "any".into(),
            name: sqlx::query_scalar(
                "SELECT name FROM tags WHERE id = ? OR id IN (SELECT new_tag_id FROM moved_tags WHERE old_tag_id = ?) \
                 LIMIT 1",
            )
            .bind(one)
            .bind(one)
            .fetch_optional(&mut *connection)
            .await?,
        }],
    };
    // A finished send that was assigned (or whose tags were) keeps the names it was sent with.
    if !c.tags.is_empty() {
        // nl-frei: Systemlauf: names of the tags of a send that is already loaded
        let kept: Option<String> =
            sqlx::query_scalar("SELECT tag_names FROM campaigns WHERE id = ? AND status = 'done'")
                .bind(c.id)
                .fetch_optional(&mut *connection)
                .await?
                .flatten();
        if let Some(kept) = kept {
            let names: Vec<&str> = kept.split(", ").collect();
            if names.len() == c.tags.len() {
                for (tag, name) in c.tags.iter_mut().zip(names) {
                    tag.name = Some(name.to_string());
                }
            }
        }
    }
    Ok(())
}

/// Creates the deliveries and sets the status; the newsletter is already locked and a draft.
async fn approve_locked(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    c: &Campaign,
    now: DateTime<Utc>,
    send_at: Option<DateTime<Utc>>,
) -> Result<u64, StoreError> {
    let id = c.id;
    // nl-frei: release after `versand_gate`/`versand_pruefen`; `recipient_condition` picks the newsletter of the send
    let angemeldet: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(*) FROM contacts c JOIN campaigns k ON k.mandant_id = c.mandant_id \
         WHERE k.id = ? AND {}",
        recipient_condition(c)
    )))
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    if angemeldet == 0 && c.tag_id.is_some() {
        return Err(StoreError::State(
            if c.tags.iter().any(|t| t.name.is_none()) {
                "Ein gewählter Tag ist gelöscht. Bitte die Empfänger neu wählen; der Newsletter bleibt Entwurf.".into()
            } else {
                format!(
                    "Niemand {} hat den Newsletter abonniert. Der Newsletter bleibt Entwurf.",
                    c.with_tags()
                )
            },
        ));
    }
    if angemeldet == 0 {
        return Err(StoreError::State(
            "Es gibt noch keine angemeldeten Kontakte, an die der Newsletter gehen könnte. Er bleibt \
             Entwurf; erst Kontakte importieren oder Anmeldungen abwarten."
                .into(),
        ));
    }
    // nl-frei: release after `versand_gate`/`versand_pruefen`; `recipient_condition` picks the newsletter of the send
    let n = sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at) \
         SELECT k.id, c.id, 'pending', ? FROM contacts c JOIN campaigns k ON k.mandant_id = c.mandant_id \
         WHERE k.id = ? AND {} ORDER BY c.id",
        recipient_condition(c)
    )))
    .bind(millis(send_at.unwrap_or(now)))
    .bind(id)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    freeze_server(tx, c).await?;
    // nl-frei: release after `versand_gate`/`versand_pruefen`
    sqlx::query(
        "UPDATE campaigns SET status = 'approved', approved_at = ?, scheduled_at = ? WHERE id = ?",
    )
    .bind(millis(now))
    .bind(send_at.map(millis))
    .bind(id)
    .execute(&mut **tx)
    .await?;
    Ok(n)
}

/// Keeps the server name for the report, the tested configuration and the server itself (a later change of the
/// customer's server or of the default does not move a released send).
async fn freeze_server(
    connection: &mut sqlx::MySqlConnection,
    c: &Campaign,
) -> Result<(), StoreError> {
    // nl-frei: release or resume after `versand_gate`/`versand_pruefen`
    let row = sqlx::query_as::<
        _,
        (
            u64,
            String,
            String,
            u16,
            String,
            String,
            String,
            String,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
        ),
    >(
        "SELECT id, label, host, port, tls, username, sender_name, sender_address, reply_to, dkim_mode, \
         dkim_selector, dkim_private_key \
         FROM customer_mailservers WHERE customer_id = ? AND (id = ? OR is_default) \
         ORDER BY id <=> ? DESC LIMIT 1",
    )
    .bind(c.mandant_id)
    .bind(c.mailserver_id)
    .bind(c.mailserver_id)
    .fetch_optional(&mut *connection)
    .await?;
    let Some((
        id,
        label,
        host,
        port,
        tls,
        username,
        sender_name,
        sender_address,
        reply_to,
        m,
        s,
        k,
    )) = row
    else {
        return Ok(());
    };
    let config = serde_json::to_string(&crate::mailserver::SendConfig {
        host: host.to_ascii_lowercase(),
        port,
        tls,
        username,
        sender_name,
        sender_address,
        reply_to,
        signature: Some(crate::mailserver::FrozenSignature {
            own: m.as_deref() == Some("own"),
            selector: s.unwrap_or_default(),
            encrypted_key: k.unwrap_or_default(),
        }),
    })
    .unwrap_or_default();
    // nl-frei: same send, checked by the caller (`versand_gate`, `versand_pruefen`)
    sqlx::query(
        "UPDATE campaigns SET server_label = ?, approved_config = ?, pause_reason = NULL, mailserver_id = ? \
         WHERE id = ?",
    )
    .bind(label)
    .bind(config)
    .bind(id)
    .bind(c.id)
    .execute(&mut *connection)
    .await?;
    Ok(())
}

/// SHA-256 over ID, subject, text and HTML (each with its length, so that boundaries are unambiguous).
pub fn fingerprint(c: &Campaign) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for teil in [
        c.id.to_string().as_str(),
        &c.subject,
        &c.body_text,
        c.body_html.as_deref().unwrap_or("\u{0}keins"),
        // Another mail server means another sender: test again.
        &format!("mailserver:{:?}", c.mailserver_id),
    ]
    .into_iter()
    .map(String::from)
    // Another audience needs a new test. Only added when set, so tested drafts without a tag stay valid
    // (and an older image after a rollback refuses to release a tag draft to everybody).
    .chain(match c.tags.as_slice() {
        _ if c.tag_id.is_none() => None,
        [one] if one.bucket == "any" => Some(format!("tag:{}", one.id)),
        _ => {
            let set = c.tag_set();
            // Choices the older columns can express keep their older text, so drafts tested before stay tested.
            Some(if set.is_plain() {
                let (word, ids) = if set.all.is_empty() {
                    ("any", &set.any)
                } else {
                    ("all", &set.all)
                };
                format!("tags:{word}:{ids:?}")
            } else {
                format!("tags:{:?}:{:?}:{:?}", set.all, set.any, set.none)
            })
        }
    }) {
        h.update((teil.len() as u64).to_be_bytes());
        h.update(teil.as_bytes());
    }
    crate::util::hex(&h.finalize())
}

/// Short code from a fingerprint.
pub fn code(fingerprint: &str) -> String {
    fingerprint[..12].to_string()
}

/// Zustand eines Newsletters in Worten.
pub fn zustand(status: &str) -> &str {
    match status {
        "draft" => "Entwurf",
        "approved" => "freigegeben, Versand beginnt",
        "sending" => "im Versand",
        "paused" => "angehalten",
        "done" => "fertig gesendet",
        x => x,
    }
}

fn check_subject(subject: &str) -> Result<(), StoreError> {
    if subject.trim().is_empty() || subject.contains(['\r', '\n']) || subject.chars().count() > 255
    {
        return Err(StoreError::State(
            "Betreff fehlt, ist zu lang oder enthält Zeilenumbrüche".into(),
        ));
    }
    Ok(())
}

/// Where the reader of a test mail enters the approval code.
#[derive(Debug, Clone, Copy)]
pub enum CodeEntry {
    /// Web UI: the code field on the draft (or on the paused newsletter).
    DraftField,
    /// Assistant and local command line: the code is named in the chat.
    Chat,
}

/// Sends the newsletter as a test to exactly one address; creates no deliveries. At the top of the mail are a new
/// approval code for exactly this version and the number of recipients on approval; the unsubscribe link is replaced by
/// a notice. Returns the version and the number of recipients.
pub async fn send_test(
    code_entry: CodeEntry,
    store: &Store,
    mailer: &dyn Mailer,
    s: &Settings,
    id: u64,
    to: &str,
) -> Result<(Campaign, u64), String> {
    to.parse::<lettre::Address>()
        .map_err(|e| format!("Adresse ungültig: {e}"))?;
    let mut c = store.campaign(id).await.map_err(|e| e.to_string())?;
    // The test mail says „noch nicht verschickt“ and carries an approval code: drafts only.
    // A paused send can be changed and then needs a new test mail, too.
    let paused = c.status == "paused";
    if c.status != "draft" && !paused {
        return Err(format!(
            "Newsletter {id} ist schon freigegeben ({}). Eine Test-Mail gibt es nur für Entwürfe und angehaltene \
             Versände; für einen neuen Newsletter einen neuen Entwurf anlegen.",
            zustand(&c.status)
        ));
    }
    // A mail from blocks is built again with what "Medien" holds now: a description or image changed there since
    // the draft was saved shows in the test mail, and the approval code then belongs to that mail.
    if let Some((blocks, ctx, text_manual)) = store
        .campaign_block_context(id, &s.public_url)
        .await
        .map_err(|e| e.to_string())?
    {
        crate::mail_blocks::validate(&blocks, &ctx)?;
        if let Some(m) = crate::mail_blocks::missing_description_message(&blocks, &ctx) {
            return Err(m);
        }
        let own_text = text_manual.then_some(c.body_text.as_str());
        let (html, text) = crate::mail_blocks::draft_content(&blocks, &ctx, own_text);
        if c.body_html.as_deref() != Some(html.as_str()) || c.body_text != text {
            store
                .update_campaign(id, &c.subject, &text, Some(&html))
                .await
                .map_err(|e| e.to_string())?;
            c = store.campaign(id).await.map_err(|e| e.to_string())?;
        }
    }
    // For a paused send: how many still wait for it.
    let empfaenger = if paused {
        store.report(id).await.map_err(|e| e.to_string())?.pending
    } else {
        store
            .count_empfaenger(id)
            .await
            .map_err(|e| e.to_string())?
    };
    let kunde = store.customer().await.map_err(|e| e.to_string())?;
    let basis = kunde.base_url(&s.public_url);
    let probe = Contact {
        id: 0,
        mandant_id: c.mandant_id,
        email: to.to_string(),
        status: crate::store::STATUS_SUBSCRIBED.into(),
        source: String::new(),
        consent_text_version: None,
        signup_at: None,
        signup_ip: None,
        confirmed_at: None,
        confirm_ip: None,
        unsubscribed_at: None,
        confirm_expires_at: None,
        unsubscribe_token: Some("test".into()),
    };
    let ms = store
        .mailserver_fuer(c.mailserver_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or(KEIN_MAILSERVER)?;
    let newsletter = store
        .newsletter_von_versand(id)
        .await
        .map_err(|e| e.to_string())?;
    let ms = newsletter.absender(&ms);
    let view = store.footer_view(&c).await.map_err(|e| e.to_string())?;
    let mut m = crate::mailer::campaign_mail(
        &ms.absender_name,
        newsletter.liste(),
        &crate::media::to_customer_address(&view, &s.public_url, &basis),
        &probe,
        &basis,
        &crate::mailer::Legal::of(&kunde),
    );
    m.inline =
        crate::mail_blocks::inline_images(store.pool(), c.mandant_id, c.body_html.as_deref())
            .await
            .map_err(|e| e.to_string())?;
    let before = store.tested_state(c.id).await.map_err(|e| e.to_string())?;
    let code = store.mark_tested(&c).await.map_err(|e| e.to_string())?;
    m.subject = format!("[Test] {}", m.subject);
    let folge = match (empfaenger, c.tag_id) {
        (n, _) if paused => {
            format!("Beim Fortsetzen geht diese Fassung an die noch offenen Empfänger ({n}).")
        }
        (0, None) => {
            "Zurzeit gibt es keine angemeldeten Kontakte; senden geht erst, wenn es welche gibt."
                .to_string()
        }
        (0, Some(_)) => format!(
            "Zurzeit hat niemand {} den Newsletter abonniert; senden geht erst, wenn es jemanden gibt.",
            c.with_tags()
        ),
        (n, _) => format!(
            "Beim Senden geht dieser Newsletter an {}.",
            audience_phrase(&c, n)
        ),
    };
    let enter = match code_entry {
        CodeEntry::Chat => "diesen Code im Chat nennen",
        CodeEntry::DraftField if paused => {
            "diesen Code beim angehaltenen Newsletter in das Feld „Code aus der Test-Mail“ eintragen"
        }
        CodeEntry::DraftField => {
            "diesen Code am Entwurf in das Feld „Code aus der Test-Mail“ eintragen"
        }
    };
    let hinweis = format!(
        "TEST-MAIL – nur zur Prüfung, noch nicht verschickt.\n{folge}\n\
         Code: {code} – zum {} {enter}. Er gilt nur für \
         genau diese Fassung.\n\
         {} unten nur im echten Newsletter.",
        if paused {
            "Fortsetzen"
        } else {
            "Versand an alle"
        },
        if view.tag_id.is_some() {
            "Die Links zum Beenden und Abmelden stehen"
        } else {
            "Der Abmelde-Link steht"
        }
    );
    // A notice instead of a link that leads nowhere; no List-Unsubscribe headers.
    let footer =
        crate::mailer::reader_footer(&ms.absender_name, newsletter.liste(), &view, &basis, "test");
    let links: Vec<(String, String)> = footer
        .only_tag
        .into_iter()
        .chain([(footer.label, footer.link)])
        .collect();
    let ersatz = "(persönlicher Link – steht nur im echten Newsletter)";
    // In an own footer the link keeps its words and its look and leads to the page "Das war eine Test-Mail".
    let test_page = crate::util::html_escape(&format!(
        "{}{}?token=test",
        s.public_url.trim_end_matches('/'),
        crate::signup_mails::TEST_PAGE
    ));
    m.body = format!(
        "{hinweis}\n{}\n\n{}",
        "=".repeat(60),
        // The longer address first: the other one is part of it on some pages.
        links
            .iter()
            .fold(m.body.clone(), |body, (_, link)| body.replace(link, ersatz))
    );
    m.html = m.html.map(|h| {
        let h = links.iter().fold(h, |h, (label, link)| {
            let label = crate::util::html_escape(label);
            let link = crate::util::html_escape(link);
            h.replace(
                &format!("<a href=\"{link}\">{label}</a>"),
                &format!("{label} {ersatz}"),
            )
            .replace(&format!("\"{link}\""), &format!("\"{test_page}\""))
        });
        let kasten = hinweis_kasten(&hinweis);
        match h.to_ascii_lowercase().find("<body") {
            Some(i) => match h[i..].find('>') {
                Some(e) => format!("{}{kasten}{}", &h[..i + e + 1], &h[i + e + 1..]),
                None => format!("{kasten}{h}"),
            },
            None => format!("{kasten}{h}"),
        }
    });
    m.headers.clear();
    let sent = mailer.send(&ms, m).await.map_err(|e| match e {
        // A test mail waits for nothing: name reason and remedy, then send again.
        SendError::Wartet(grund) => format!(
            "Die Test-Mail ist nicht rausgegangen. {grund} Es wurde nichts an Empfänger geschickt. \
             Sobald das erledigt ist, die Test-Mail erneut senden."
        ),
        e => format!(
            "Die Test-Mail ist nicht rausgegangen. Der Postausgang meldet: {}. Es wurde nichts an \
             Empfänger geschickt. In ein paar Minuten erneut versuchen; bleibt es dabei, die \
             Mailserver unter „Mailserver“ prüfen (dort gibt es eine eigene Test-Mail).",
            e.to_string().trim_end_matches('.')
        ),
    });
    if let Err(message) = sent {
        store
            .restore_tested(c.id, &code, before)
            .await
            .map_err(|e| e.to_string())?;
        return Err(message);
    }
    Ok((c, empfaenger))
}

/// The mail for the preview of the administration: the same structure as when sending (`campaign_mail`), only with a
/// placeholder token in the unsubscribe link instead of a reader's token.
pub fn vorschau_mail(
    absender_name: &str,
    liste: Option<&str>,
    c: &Campaign,
    basis: &str,
    legal: &crate::mailer::Legal,
) -> crate::mailer::Mail {
    let platzhalter = Contact {
        id: 0,
        mandant_id: c.mandant_id,
        email: "vorschau@example.test".into(),
        status: crate::store::STATUS_SUBSCRIBED.into(),
        source: String::new(),
        consent_text_version: None,
        signup_at: None,
        signup_ip: None,
        confirmed_at: None,
        confirm_ip: None,
        unsubscribed_at: None,
        confirm_expires_at: None,
        unsubscribe_token: Some("vorschau".into()),
    };
    crate::mailer::campaign_mail(absender_name, liste, c, &platzhalter, basis, legal)
}

/// Puts `<base target="_blank">` into the mail HTML of the preview, so that clicks on links do not load in the frame
/// (the sandbox without pop-ups then blocks them). The rest stays byte for byte the mail as sent.
pub fn vorschau_html(html: &str) -> String {
    with_head(html, "<base target=\"_blank\">")
}

/// Puts `head` at the start of the document, wherever that is in a pasted mail.
pub fn with_head(html: &str, head: &str) -> String {
    let klein = html.to_ascii_lowercase();
    let nach = |marke: &str| {
        klein
            .find(marke)
            .and_then(|i| klein[i..].find('>').map(|e| i + e + 1))
    };
    let stelle = nach("<head")
        .or_else(|| nach("<html"))
        .or_else(|| nach("<!doctype"))
        .unwrap_or(0);
    format!("{}{head}{}", &html[..stelle], &html[stelle..])
}

/// Without a mail server nothing goes out (fresh installation, nothing created in the administration yet).
pub const KEIN_MAILSERVER: &str = "Es ist noch kein Mailserver eingerichtet. Bitte in der Verwaltung unter \
„Mailserver“ einen anlegen; erst dann gehen Mails hinaus.";

/// Notice box at the top of the test mail (HTML), lines of the notice escaped.
fn hinweis_kasten(hinweis: &str) -> String {
    format!(
        "<div style=\"border:2px solid #b45309;background:#fffbeb;color:#1f2937;padding:12px 16px;\
         margin:0 0 24px;font-family:sans-serif;font-size:15px;line-height:1.5\">{}</div>",
        hinweis
            .lines()
            .map(crate::util::html_escape)
            .collect::<Vec<_>>()
            .join("<br>")
    )
}

/// Whether a plain reason of `grund_einfach` blames the outgoing server rather than the recipient.
pub fn is_server_outage(reason: &str) -> bool {
    reason.starts_with("Der Mailserver für den Versand")
}

/// The state of a delivery `d` as people see it: a bounced one did not arrive.
pub const DELIVERY_STATE: &str = "IF(d.bounced_at IS NULL, d.status, 'failed')";

/// Translates the stored error of a delivery (often the raw, English text of the mail server) into a short reason in
/// plain language, without server codes.
pub fn grund_einfach(roh: &str) -> &'static str {
    let r = roh.to_ascii_lowercase();
    let hat = |w: &[&str]| w.iter().any(|x| r.contains(x));
    // Answers of a mail server carry a code: „permanent error (550): …“, „transient error (451): …“.
    let antwort_endgueltig = r.contains("permanent error (");
    let antwort_voruebergehend = r.contains("transient error (");
    if r.contains("versand unterbrochen") {
        "Versand wurde unterbrochen; ob die Mail angekommen ist, ist unklar. Sie wird nicht von selbst noch einmal \
         geschickt."
    } else if r.starts_with("empfänger ungültig") {
        GRUND_FALSCH_GESCHRIEBEN
    } else if !antwort_endgueltig && !antwort_voruebergehend && !r.starts_with("smtp:") {
        // Error while building the mail (mailer::build): a matter of the system, not of the recipient.
        "Die Mail ließ sich nicht erstellen. Das liegt nicht an der Adresse, sondern am Newsletter-System; \
         bitte die technische Betreuung informieren."
    } else if r.contains("network error") && !antwort_endgueltig && !antwort_voruebergehend {
        // Noted before a broken connection counted as unclear (card 043186DB).
        "Die Verbindung zum Mailserver für den Versand ist abgebrochen; ob die Mail angekommen ist, ist unklar. \
         Sie wird nicht von selbst noch einmal geschickt."
    } else if r.contains("response error") {
        // The outgoing server answered, but unintelligibly (lettre: Kind::Response).
        "Der Mailserver für den Versand hat unverständlich geantwortet; ob die Mail rausgegangen ist, ist unklar. \
         Sie wird nicht von selbst noch einmal geschickt. Das liegt nicht an der Adresse; bitte die technische Betreuung \
         informieren."
    } else if !antwort_endgueltig
        && !antwort_voruebergehend
        && hat(&["connection error", "tls", "timed out", "timeout"])
    {
        // No connection to the outgoing server (connection, network, timeout, encryption).
        "Der Mailserver für den Versand war nicht erreichbar, die Mail ist nicht rausgegangen. Das liegt nicht an der \
         Adresse; bitte die technische Betreuung informieren."
    } else if !antwort_endgueltig && !antwort_voruebergehend {
        // Other error without an answer of a mail server (e.g. lettre „internal client error“).
        "Die Mail ließ sich nicht übergeben. Das liegt nicht an der Adresse, sondern am Newsletter-System; \
         bitte die technische Betreuung informieren."
    } else if hat(&[
        "5.2.2",
        "(552)",
        "mailbox full",
        "quota",
        "insufficient storage",
    ]) {
        "Postfach ist voll."
    } else if hat(&[
        "5.1.1",
        "5.1.0",
        "user unknown",
        "unknown user",
        "no such user",
        "does not exist",
        "mailbox unavailable",
        "recipient address rejected",
        "invalid recipient",
        "postfach unbekannt",
    ]) {
        GRUND_POSTFACH_FEHLT
    } else if hat(&["5.1.2", "5.4.4", "domain not found", "no mx"]) {
        GRUND_ANBIETER_FEHLT
    } else if r.starts_with("smtp:") && antwort_endgueltig {
        // An answer while handing over comes from the own outgoing server, not from the recipient's.
        "Der Mailserver für den Versand hat die Mail abgelehnt (zum Beispiel als unerwünscht eingestuft). \
         Passiert das bei vielen Adressen, bitte die technische Betreuung informieren."
    } else if r.starts_with("smtp:") {
        "Der Mailserver für den Versand hat sie mehrmals abgelehnt. Bitte die technische Betreuung informieren."
    } else if antwort_endgueltig {
        "Der Mailserver des Empfängers hat die Mail abgelehnt (zum Beispiel als unerwünscht eingestuft). \
         Passiert das bei vielen Adressen, bitte die technische Betreuung informieren."
    } else {
        "Der Mailserver des Empfängers hat die Mail mehrmals nur vorübergehend abgelehnt; sie ist nicht \
         angekommen. Beim nächsten Newsletter wird die Adresse wieder versucht."
    }
}

const GRUND_FALSCH_GESCHRIEBEN: &str = "Die Adresse ist falsch geschrieben (zum Beispiel fehlt das @ oder es \
steht ein Leerzeichen darin) und lässt sich so nicht verschicken.";
const GRUND_POSTFACH_FEHLT: &str =
    "Postfach gibt es nicht (Adresse vermutlich veraltet oder vertippt).";
const GRUND_ANBIETER_FEHLT: &str = "Die Adresse gibt es nicht (unbekannter Mailanbieter).";

/// What the customer can do about addresses that do not exist as entered. Same wording in the report mail and in the
/// answer of `bericht` to the assistant.
pub const HINWEIS_ADRESSEN: &str = "Was tun? Wenn Sie die richtige Adresse kennen, tragen Sie sie in der \
Verwaltung unter „Empfänger“ mit „Empfänger hinzufügen“ ein. Die Person bekommt dann eine Mail zum Bestätigen. \
Oder sie meldet sich selbst neu an, über die Anmeldung auf der Website.";

/// The hint about addresses, if at least one address is wrong, outdated or unknown; it does not fit for a full mailbox,
/// rejection, interruption or system errors.
pub fn hinweis_adressen(failed: &[FailedDelivery]) -> Option<&'static str> {
    failed
        .iter()
        .any(|f| {
            [
                GRUND_FALSCH_GESCHRIEBEN,
                GRUND_POSTFACH_FEHLT,
                GRUND_ANBIETER_FEHLT,
            ]
            .contains(&grund_einfach(&f.error))
        })
        .then_some(HINWEIS_ADRESSEN)
}

/// What the report says about failed recipients who were deleted afterwards; `listed` others stand above it.
pub fn deleted_note(n: u64, listed: usize) -> String {
    let further = if listed == 0 { "" } else { "weitere " };
    if n == 1 {
        format!("Eine {further}nicht erreichbare Adresse wurde inzwischen gelöscht.")
    } else {
        format!("{n} {further}nicht erreichbare Adressen wurden inzwischen gelöscht.")
    }
}

fn report_link(public_url: &str, c: &Campaign) -> String {
    format!(
        "{}/admin/campaigns/{}?newsletter={}",
        public_url.trim_end_matches('/'),
        c.id,
        c.mandant_id
    )
}

impl Store {
    /// The report in the words somebody published for this newsletter.
    async fn own_report(
        &self,
        sender: &str,
        public_url: &str,
        to: &str,
        c: &Campaign,
        r: &Report,
    ) -> Option<crate::mailer::Mail> {
        let newsletter = self.newsletter_von_versand(c.id).await.ok()?.id;
        let link = report_link(public_url, c);
        let values = crate::signup_mails::TeamValues::report(&report_values(c, r, &link));
        let kind = crate::signup_mails::Kind::SendReport;
        crate::signup_mails::team::own_mail(self, kind, Some(newsletter), sender, values, to).await
    }
}

/// Report after sending: numbers and unreachable addresses with reason.
pub fn report_mail(
    sender_name: &str,
    accent: &str,
    public_url: &str,
    to: &str,
    c: &Campaign,
    r: &Report,
) -> crate::mailer::Mail {
    let link = report_link(public_url, c);
    report_mail_of(sender_name, accent, to, &report_values(c, r, &link))
}

/// What a report says about a campaign.
fn report_values<'a>(
    c: &'a Campaign,
    r: &'a Report,
    link: &'a str,
) -> crate::admin_mail::Report<'a> {
    crate::admin_mail::Report {
        subject: &c.subject,
        sent: format!("{} von {}", r.sent, r.total),
        skipped: r.skipped,
        failed_deleted: r.failed_deleted,
        failed: r
            .failed
            .iter()
            .map(|f| (f.email.as_str(), grund_einfach(&f.error)))
            .collect(),
        hint: hinweis_adressen(&r.failed),
        link,
    }
}

/// The usual report, as it goes out while nobody changed it under "Mails an Leser".
pub(crate) fn report_mail_of(
    sender_name: &str,
    accent: &str,
    to: &str,
    r: &crate::admin_mail::Report<'_>,
) -> crate::mailer::Mail {
    let mut body = format!(
        "Guten Tag,\n\nder Newsletter „{}“ ist fertig verschickt.\n\n\
         Gesendet: {}\n\
         Übersprungen (inzwischen abgemeldet): {}\n\
         Nicht erreichbar: {}\n",
        r.subject,
        r.sent,
        r.skipped,
        r.failed.len() as u64 + r.failed_deleted
    );
    for (address, reason) in &r.failed {
        body.push_str(&format!("- {address}: {reason}\n"));
    }
    if r.failed_deleted > 0 {
        body.push_str(&format!(
            "{}\n",
            deleted_note(r.failed_deleted, r.failed.len())
        ));
    }
    if let Some(h) = r.hint {
        body.push_str(&format!("\n{h}\n"));
    }
    body.push_str(&format!("\nBericht ansehen:\n{}\n", r.link));
    body.push_str(&format!(
        "\nDiese Rückmeldung kommt automatisch vom Newsletter-System von {sender_name}.\n"
    ));
    crate::mailer::Mail {
        to: to.to_string(),
        subject: format!("Versand abgeschlossen: {}", r.subject),
        body,
        headers: vec![],
        html: Some(crate::admin_mail::report(sender_name, accent, r)),
        inline: vec![],
    }
}

/// Sends a finished newsletter again to those it did not reach. Nothing is queued while the mail server still does
/// not answer.
pub async fn resend_unreached(
    store: &Store,
    mailer: &dyn Mailer,
    id: u64,
    include_unclear: bool,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    let c = store.campaign(id).await?;
    if c.status == "done" {
        let ms = store
            .mailserver_fuer(c.mailserver_id)
            .await?
            .ok_or_else(|| StoreError::State(KEIN_MAILSERVER.into()))?;
        if let Err(e) = mailer.check(&ms).await {
            let reason = match e {
                SendError::Wartet(grund) => grund,
                e => {
                    tracing::warn!("Resend of campaign {id}: mail server check failed: {e}");
                    "Der Mailserver für den Versand ist noch nicht erreichbar. Bitte später erneut versuchen.".into()
                }
            };
            return Err(StoreError::State(format!(
                "{reason} Es wurde nichts gesendet."
            )));
        }
    }
    store.resend_unreached(id, include_unclear, now).await
}

/// One pass of sending: works off due deliveries until nothing is due or a throttle limit is reached. Returns the
/// number of mails sent. Per database only one runs at a time (named lock); a second concurrent call returns
/// immediately.
pub async fn run_once(
    store: &Store,
    mailer: &dyn Mailer,
    s: &Settings,
    now: DateTime<Utc>,
) -> Result<usize, StoreError> {
    let mut lock = store.pool().acquire().await?;
    let got: Option<i64> = sqlx::query_scalar("SELECT GET_LOCK(CONCAT('versand:', DATABASE()), 0)")
        .fetch_one(&mut *lock)
        .await?;
    if got != Some(1) {
        return Ok(0);
    }
    // Confirmation mails first: someone is waiting for them.
    let clock = RoundClock::starting_at(now);
    let res = match crate::confirmation_queue::pass(store, mailer, s, &clock).await {
        Ok(_) => pass(store, mailer, s, &clock).await,
        Err(e) => Err(e),
    };
    sqlx::query("DO RELEASE_LOCK(CONCAT('versand:', DATABASE()))")
        .execute(&mut *lock)
        .await?;
    res
}

/// The time within one round of the send loop: the given start plus what has passed since.
pub(crate) struct RoundClock {
    start: DateTime<Utc>,
    since: std::time::Instant,
}

impl RoundClock {
    fn starting_at(start: DateTime<Utc>) -> Self {
        Self {
            start,
            since: std::time::Instant::now(),
        }
    }

    pub(crate) fn now(&self) -> DateTime<Utc> {
        self.start + self.since.elapsed()
    }
}

fn tracking_id() -> String {
    crate::util::hex(&rand::random::<[u8; 16]>())
}

async fn pass(
    store: &Store,
    mailer: &dyn Mailer,
    s: &Settings,
    clock: &RoundClock,
) -> Result<usize, StoreError> {
    let pool = store.pool();
    // Stuck deliveries (crash between locking and result): delivery unclear, so do not send again, but report as
    // failed.
    // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
    sqlx::query(
        "UPDATE deliveries SET status = 'failed', locked_at = NULL, failure_group = 'unclear', \
         last_error = 'Versand unterbrochen (Programm beendet); Zustellung unklar, nicht erneut gesendet' \
         WHERE status = 'sending' AND locked_at < ?",
    )
    .bind(millis(clock.now() - stale_after()))
    .execute(pool)
    .await?;

    // Keyed by the last text change too: a send corrected while paused must not come from the cache.
    let mut campaigns: std::collections::HashMap<(u64, Option<NaiveDateTime>), Campaign> =
        Default::default();
    // What each customer may send through (every server, its own marked); limits count per server.
    let mut server: std::collections::HashMap<(u64, u64), crate::mailserver::Mailserver> =
        Default::default();
    // Images sent inside the mail, read once per campaign version.
    let mut inline: std::collections::HashMap<
        (u64, Option<NaiveDateTime>),
        Vec<crate::mailer::InlineImage>,
    > = Default::default();
    for customer in crate::customer::list_all(store).await? {
        for m in store.mailserver_liste(customer.id).await? {
            server.insert((customer.id, m.id), m);
        }
    }
    // Per customer: addresses of its pages (unsubscribe links) and recipients of the report.
    let kunden: std::collections::HashMap<u64, crate::customer::Customer> =
        crate::customer::list_all(store)
            .await?
            .into_iter()
            .map(|m| (m.id, m))
            .collect();
    // Newsletters without a chosen mail server go over the default of their tenant. As an expression instead of a join,
    // so that locking the delivery does not also lock rows of the mail servers.
    let standard = match server
        .iter()
        .filter(|(_, m)| m.used_here)
        .map(|((customer, id), _)| format!(" WHEN {customer} THEN {id}"))
        .collect::<String>()
    {
        w if w.is_empty() => "NULL".to_string(),
        w => format!("CASE c.mandant_id{w} END"),
    };
    let mut sent = 0;
    loop {
        // The time of this mail, not of the round: the limits, send times and pauses count from it.
        let now = clock.now();
        let zaehler = store.send_counts_je_mailserver(now).await?;
        // (customer, server) pairs below the server's limit.
        let free: Vec<String> = server
            .iter()
            .filter(|(_, m)| {
                m.grenzen
                    .allows(&zaehler.get(&m.id).copied().unwrap_or_default())
            })
            .map(|((customer, id), _)| format!("({customer},{id})"))
            .collect();
        if free.is_empty() {
            break;
        }
        let pairs = free.join(",");
        let mut tx = pool.begin().await?;
        // Only deliveries over mail servers below their limit; without a chosen mail server the default applies.
        // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
        let row: Option<(u64, u64, u64, u32, u64, Option<NaiveDateTime>)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT d.id, d.campaign_id, d.contact_id, d.attempts, CAST(COALESCE(c.mailserver_id, {standard}) AS UNSIGNED) AS ms, \
             c.text_changed_at \
             FROM deliveries d JOIN campaigns c ON c.id = d.campaign_id \
             WHERE d.status = 'pending' AND d.next_attempt_at <= ? AND c.status IN ('approved', 'sending') \
             AND (c.mandant_id, COALESCE(c.mailserver_id, {standard})) IN ({pairs}) \
             ORDER BY d.next_attempt_at, d.id LIMIT 1 FOR UPDATE SKIP LOCKED"
        )))
        .bind(millis(now))
        .fetch_optional(&mut *tx)
        .await?;
        let Some((did, cid, kid, attempts, ms_id, changed_at)) = row else {
            tx.commit().await?;
            break;
        };
        let mut contact = contact_by_id(&mut *tx, kid).await?;
        let campaign = match campaigns.get(&(cid, changed_at)) {
            Some(c) => c.clone(),
            None => {
                let c = store.fuer(contact.mandant_id).campaign(cid).await?;
                campaigns.insert((cid, changed_at), c.clone());
                c
            }
        };
        // Still wanted? Checked right before sending, the person may have left since the release.
        // With several newsletters the subscription of this campaign's newsletter counts, and its link goes along.
        let newsletter = store.newsletter_von_versand(cid).await?;
        let mut subscribed = contact.status == crate::store::STATUS_SUBSCRIBED;
        if subscribed && newsletter.liste().is_some() {
            // nl-frei: Systemlauf: send loop, subscription of exactly this send
            let entry: Option<(String, Option<String>)> = sqlx::query_as(
                "SELECT status, unsubscribe_token FROM abos WHERE contact_id = ? AND newsletter_id = ?",
            )
            .bind(kid)
            .bind(newsletter.id)
            .fetch_optional(&mut *tx)
            .await?;
            match entry {
                Some((status, token)) if status == crate::store::STATUS_SUBSCRIBED => {
                    contact.unsubscribe_token = token
                }
                _ => subscribed = false,
            }
        }
        // The campaign as this person sees it: a tag mail names only the tags they entered themselves.
        let mut view = campaign.clone();
        let skip = if campaign.tag_id.is_none() {
            (!subscribed).then_some("abgemeldet")
        } else {
            let mut mine = vec![];
            let mut token: Option<String> = None;
            let mut satisfied = std::collections::HashSet::new();
            let mut blocked = false;
            for tag in &campaign.tags {
                if tag.bucket == "none" {
                    // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
                    let has: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                        "SELECT EXISTS (SELECT 1 FROM contacts c WHERE c.id = ? AND {})",
                        has_tag(tag.id)
                    )))
                    .bind(kid)
                    .fetch_one(&mut *tx)
                    .await?;
                    blocked |= has != 0;
                    continue;
                }
                // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
                let entry: Option<Option<String>> =
                    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                        "SELECT ta.token FROM contacts c JOIN tag_anmeldungen ta ON {} \
                     WHERE c.id = ? AND {} ORDER BY ta.id DESC LIMIT 1",
                        own_entry(tag.id),
                        has_tag(tag.id)
                    )))
                    .bind(kid)
                    .fetch_optional(&mut *tx)
                    .await?;
                if let Some(Some(t)) = entry {
                    token.get_or_insert(t);
                    mine.push(tag.clone());
                    satisfied.insert(tag.id);
                } else if subscribed {
                    // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
                    let has: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                        "SELECT EXISTS (SELECT 1 FROM contacts c WHERE c.id = ? AND {})",
                        has_tag(tag.id)
                    )))
                    .bind(kid)
                    .fetch_one(&mut *tx)
                    .await?;
                    if has != 0 {
                        satisfied.insert(tag.id);
                    }
                }
            }
            let set = campaign.tag_set();
            let got = |ids: &[u64]| ids.iter().filter(|t| satisfied.contains(t)).count();
            let wanted = !blocked
                && got(&set.all) == set.all.len()
                && (set.any.is_empty() || got(&set.any) > 0)
                && subscribed;
            if mine.is_empty() {
                // The tags only filtered the subscribers: footer and link of the newsletter.
                view.set_tags(vec![]);
            } else {
                for t in &mut mine {
                    t.bucket = "all".into();
                }
                view.tags = mine;
                // The links in this mail name the campaign, so that one click leaves all of its tags, or its newsletter
                // (base64url has no dot).
                contact.unsubscribe_token = token.map(|t| format!("{t}.{cid}"));
            }
            (!wanted || contact.status == crate::store::STATUS_CLEANED).then_some("ausgetragen")
        };
        if let Some(reason) = skip {
            // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
            sqlx::query("UPDATE deliveries SET status = 'skipped', last_error = ? WHERE id = ?")
                .bind(reason)
                .bind(did)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            continue;
        }
        // Lock and commit before the SMTP call: no restart sends this delivery again.
        // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
        sqlx::query(
            "UPDATE deliveries SET status = 'sending', locked_at = ?, attempts = attempts + 1, \
             tracking_id = COALESCE(tracking_id, ?) WHERE id = ?",
        )
        .bind(millis(now))
        .bind(tracking_id())
        .bind(did)
        .execute(&mut *tx)
        .await?;
        // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
        sqlx::query("UPDATE campaigns SET status = 'sending' WHERE id = ? AND status = 'approved'")
            .bind(cid)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        let mut chosen = server[&(contact.mandant_id, ms_id)].clone();
        // nl-frei: Systemlauf: tested configuration of exactly this send
        let frozen: Option<String> =
            sqlx::query_scalar("SELECT approved_config FROM campaigns WHERE id = ?")
                .bind(cid)
                .fetch_one(pool)
                .await?;
        if let Some(mut config) =
            frozen.and_then(|t| serde_json::from_str::<crate::mailserver::SendConfig>(&t).ok())
        {
            if config.signature.is_none() {
                config.signature = store
                    .signature_of_address(&config.sender_address, ms_id)
                    .await?;
            }
            config.apply(&mut chosen);
        }
        let ms = &newsletter.absender(&chosen);
        let kunde = kunden.get(&campaign.mandant_id);
        let basis = kunde.map_or_else(|| s.public_url.clone(), |k| k.base_url(&s.public_url));
        let mut mail = crate::mailer::campaign_mail(
            &ms.absender_name,
            newsletter.liste(),
            &crate::media::to_customer_address(&view, &s.public_url, &basis),
            &contact,
            &basis,
            &kunde.map(crate::mailer::Legal::of).unwrap_or_default(),
        );
        // The mark under which a later bounce is matched to this delivery.
        // nl-frei: Systemlauf: the send worker reads the mark of the delivery it has just claimed.
        let mark: String = sqlx::query_scalar("SELECT tracking_id FROM deliveries WHERE id = ?")
            .bind(did)
            .fetch_one(pool)
            .await?;
        mail.headers
            .push((crate::bounces::MARK_HEADER.to_string(), mark));
        mail.inline = match inline.get(&(cid, changed_at)) {
            Some(i) => i.clone(),
            None => {
                let i = crate::mail_blocks::inline_images(
                    pool,
                    campaign.mandant_id,
                    campaign.body_html.as_deref(),
                )
                .await?;
                inline.insert((cid, changed_at), i.clone());
                i
            }
        };
        let attempt = attempts + 1;
        let result = mailer.send(ms, mail).await;
        let now = clock.now();
        let q = match result {
            Ok(()) => {
                sent += 1;
                // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
                sqlx::query(
                    "UPDATE deliveries SET status = 'sent', sent_at = ?, locked_at = NULL, last_error = NULL \
                     WHERE id = ?",
                )
                .bind(millis(now))
            }
            Err(SendError::Temporary(e)) if attempt < s.max_attempts => {
                tracing::warn!("Send to contact {kid}, attempt {attempt}: {e}");
                // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
                sqlx::query(
                    "UPDATE deliveries SET status = 'pending', locked_at = NULL, next_attempt_at = ?, \
                     last_error = ? WHERE id = ?",
                )
                .bind(millis(now + retry_delay(attempt)))
                .bind(short(&e))
            }
            Err(SendError::Wartet(e)) => {
                // Waits for an approval or a password: no failed attempt, no ending in an error. The other open
                // deliveries of the newsletter wait along, so that not each one runs into the block on its own.
                tracing::warn!("Send to contact {kid} waits: {e}");
                let bis = millis(now + wartepause());
                let grund = short(&format!("{WARTET_VORSATZ}{e}"));
                // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
                sqlx::query(
                    "UPDATE deliveries SET next_attempt_at = ?, last_error = ? WHERE campaign_id = ? \
                     AND status = 'pending' AND next_attempt_at < ?",
                )
                .bind(bis)
                .bind(&grund)
                .bind(cid)
                .bind(bis)
                .execute(pool)
                .await?;
                // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
                sqlx::query(
                    "UPDATE deliveries SET status = 'pending', locked_at = NULL, attempts = IF(attempts > 0, attempts - 1, 0), \
                     next_attempt_at = ?, last_error = ? WHERE id = ?",
                )
                .bind(bis)
                .bind(grund)
            }
            Err(SendError::NoAnswer(e)) => {
                tracing::warn!("mail server {ms_id} gave no answer for contact {kid}");
                // Everything else for this server waits, so that it neither burns one recipient after the other
                // nor holds up the sends over other servers.
                let until = millis(now + silent_server_pause());
                // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
                sqlx::query(sqlx::AssertSqlSafe(format!(
                    "UPDATE deliveries d JOIN campaigns c ON c.id = d.campaign_id \
                     SET d.next_attempt_at = ?, d.last_error = ? WHERE d.status = 'pending' \
                     AND d.next_attempt_at < ? AND COALESCE(c.mailserver_id, {standard}) = ? \
                     AND (c.scheduled_at IS NULL OR c.scheduled_at <= ?)"
                )))
                .bind(until)
                .bind(format!("{WARTET_VORSATZ}Der Mailserver antwortet nicht."))
                .bind(until)
                .bind(ms_id)
                .bind(millis(now))
                .execute(pool)
                .await?;
                // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
                sqlx::query(
                    "UPDATE deliveries SET status = 'failed', locked_at = NULL, failure_group = 'unclear', \
                     last_error = ? WHERE id = ?",
                )
                .bind(short(&e))
            }
            Err(e) => {
                tracing::warn!("Send to contact {kid} failed for good: {e}");
                // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
                sqlx::query(
                    "UPDATE deliveries SET status = 'failed', locked_at = NULL, failure_group = ?, last_error = ? \
                     WHERE id = ?",
                )
                .bind(
                    match e {
                        SendError::Permanent(_) => FailureGroup::Dead,
                        SendError::Unclear(_) => FailureGroup::Unclear,
                        _ => FailureGroup::NotDelivered,
                    }
                    .as_str(),
                )
                .bind(short(&e.to_string()))
            }
        };
        q.bind(did).execute(pool).await?;
    }

    // Also a send paused while its last mail was on the way: nothing is left to resume.
    // Newsletters without open deliveries are done; each gets exactly one report (the pass runs under the named lock,
    // the change to 'done' happens only once).
    // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
    let fertig: Vec<(u64, u64)> = sqlx::query_as(
        "SELECT c.id, c.mandant_id FROM campaigns c WHERE c.status IN ('approved', 'sending', 'paused') AND NOT EXISTS \
         (SELECT 1 FROM deliveries d WHERE d.campaign_id = c.id AND d.status IN ('pending', 'sending'))",
    )
    .fetch_all(pool)
    .await?;
    let now = clock.now();
    for (cid, mandant) in fertig {
        let store = store.fuer(mandant);
        // nl-frei: Systemlauf: send loop works off deliveries, no view of a person
        let r = sqlx::query(
            "UPDATE campaigns SET status = 'done', finished_at = ?, server_label = COALESCE(server_label, ?) \
             WHERE id = ? AND status IN ('approved', 'sending', 'paused')",
        )
        .bind(millis(now))
        .bind(
            // Sends released before the name was kept at release.
            store
                .mailserver_fuer(store.campaign(cid).await?.mailserver_id)
                .await?
                .map(|m| m.bezeichnung),
        )
        .bind(cid)
        .execute(pool)
        .await?;
        if r.rows_affected() == 0 {
            continue;
        }
        let c = store.campaign(cid).await?;
        let bericht = store.report(cid).await?;
        let Some(ms) = store.mailserver_fuer(c.mailserver_id).await? else {
            continue;
        };
        let an = kunden
            .get(&mandant)
            .map_or_else(Vec::new, |k| k.feedback_addresses());
        for to in &an {
            let accent = kunden
                .get(&mandant)
                .map_or(crate::customer::DEFAULT_COLOR, |k| k.color());
            let mail = store
                .fuer(mandant)
                .own_report(&ms.absender_name, &s.public_url, to, &c, &bericht)
                .await
                .unwrap_or_else(|| {
                    report_mail(&ms.absender_name, accent, &s.public_url, to, &c, &bericht)
                });
            if let Err(e) = mailer.send(&ms, mail).await {
                tracing::warn!("Report of campaign {cid} to {to}: {e}");
            }
        }
    }
    Ok(sent)
}

/// Starts sending in the background: one pass every `poll`.
pub fn spawn(
    store: Store,
    mailer: std::sync::Arc<dyn Mailer>,
    s: Settings,
    poll: std::time::Duration,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        // The same background run tidies the media once an hour.
        let mut aufgeraeumt = DateTime::<Utc>::MIN_UTC;
        // The log keeps two years; once a day older entries are deleted.
        let mut protokoll_bereinigt = DateTime::<Utc>::MIN_UTC;
        loop {
            let jetzt = Utc::now();
            if let Err(e) = run_once(&store, mailer.as_ref(), &s, jetzt).await {
                tracing::error!("Send loop: {e}");
            }
            if jetzt - aufgeraeumt >= chrono::Duration::hours(1) {
                aufgeraeumt = jetzt;
                if let Err(e) = store.adopt_photos().await {
                    tracing::error!("adopting photos into media: {e}");
                }
                if let Err(e) = store.purge_previous_media(jetzt).await {
                    tracing::error!("dropping previous media versions: {e}");
                }
                // Only newsletters that switched their deletion periods on.
                match crate::retention::run(&store, jetzt).await {
                    Ok(d) if d.total() > 0 => tracing::info!(
                        "Deletion periods: {} unconfirmed and {} unsubscribed addresses deleted",
                        d.unconfirmed,
                        d.unsubscribed
                    ),
                    Ok(_) => {}
                    Err(e) => tracing::error!("Deletion periods: {e}"),
                }
            }
            if jetzt - protokoll_bereinigt >= chrono::Duration::days(1) {
                protokoll_bereinigt = jetzt;
                match crate::audit::purge(store.pool(), jetzt).await {
                    Ok(n) if n > 0 => {
                        tracing::info!("Audit log: deleted {n} entries older than two years")
                    }
                    Ok(_) => {}
                    Err(e) => tracing::error!("Clean up audit log: {e}"),
                }
            }
            tokio::time::sleep(poll).await;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hinweis_kasten_maskiert_apostroph_und_sonderzeichen() {
        let k = hinweis_kasten("Zeile mit 'Apostroph' & <Tag> \"x\"\nzweite Zeile");
        assert!(
            k.contains(
                "Zeile mit &#39;Apostroph&#39; &amp; &lt;Tag&gt; &quot;x&quot;<br>zweite Zeile"
            ),
            "{k}"
        );
    }
}
