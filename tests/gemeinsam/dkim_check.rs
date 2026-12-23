//! DKIM verification by a foreign implementation (mail-auth), as a receiving server does it. The published DNS value
//! is handed over through the resolver cache, so no DNS query leaves the test.

use std::{borrow::Borrow, hash::Hash, time::Instant};

use mail_auth::{
    AuthenticatedMessage, DkimResult, DnsCache, MessageAuthenticator, NoCache, Parameters,
    ResolverCache, TxtRecord, dkim::DomainKey, dns::TxtRecordParser,
};

/// Answers every TXT lookup with the one record.
struct Dns(TxtRecord);

impl ResolverCache<Box<str>, TxtRecord> for Dns {
    fn get<Q>(&self, _: &Q) -> Option<TxtRecord>
    where
        Box<str>: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        Some(self.0.clone())
    }
    fn remove<Q>(&self, _: &Q) -> Option<TxtRecord>
    where
        Box<str>: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        None
    }
    fn insert(&self, _: Box<str>, _: TxtRecord, _: Instant) {}
}

impl DnsCache for Dns {
    type Txt = Dns;
    type Mx = NoCache;
    type Ipv4 = NoCache;
    type Ipv6 = NoCache;
    type Ptr = NoCache;
    fn txt(&self) -> Option<&Dns> {
        Some(self)
    }
    fn mx(&self) -> Option<&NoCache> {
        None
    }
    fn ipv4(&self) -> Option<&NoCache> {
        None
    }
    fn ipv6(&self) -> Option<&NoCache> {
        None
    }
    fn ptr(&self) -> Option<&NoCache> {
        None
    }
}

/// `dns_value` is the text of the `_domainkey` entry (`v=DKIM1; k=rsa; p=…`).
pub async fn verify(raw: &[u8], dns_value: &str) -> Result<(), String> {
    let key = DomainKey::parse(dns_value.as_bytes()).map_err(|e| format!("record: {e}"))?;
    let dns = Dns(TxtRecord::from(key));
    let message = AuthenticatedMessage::parse(raw).ok_or("unreadable message")?;
    let resolver = MessageAuthenticator::new_cloudflare().map_err(|e| e.to_string())?;
    let results = resolver
        .verify_dkim(Parameters::new(&message).with_cache(&dns))
        .await;
    match results.first() {
        Some(r) if r.result() == &DkimResult::Pass => Ok(()),
        Some(r) => Err(format!("{:?}", r.result())),
        None => Err("no DKIM signature".into()),
    }
}
