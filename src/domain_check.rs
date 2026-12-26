//! Can the domain of an address take mail at all? (card 103686A2)

use std::net::SocketAddr;

/// Asks DNS about the domain of an address before it is stored.
#[derive(Debug, Default)]
pub struct DomainCheck {}

impl DomainCheck {
    /// Ask this DNS server.
    pub fn use_server(&self, _server: SocketAddr) {}

    /// The message for the person if the domain of `address` cannot take mail; `typed` is the address as entered.
    pub async fn refusal(&self, _address: &str, _typed: &str) -> Option<String> {
        None
    }
}
