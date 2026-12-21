//! Honeypot trap paths with bounded, expiring peer bans.
//!
//! **Risk reduced:** automated scanners probing well-known sensitive paths
//! (`/.env`, `/.git/config`, `/wp-login.php`…) and then continuing to probe the
//! application.
//!
//! **How:** [`HoneypotLayer`] matches complete request paths against an exact
//! trap list and refuses every hit with `403`. A direct hit bans the socket
//! peer's IPv4 address, or its whole IPv6 /64, in this process (15 minutes by
//! default). A load a page initiated, and a navigation the person at the browser started (a link
//! opened from a mail, a chat or a QR code, a typed address), are refused but
//! not banned, so a lure in a page or a link cannot ban the people it
//! reaches.
//!
//! **Known limits:** scanners that skip the trap paths are not detected, and
//! rotating addresses across wider ranges (several IPv6 /64s, a botnet) avoids
//! the ban. Bans are not shared between instances and are lost on restart. A
//! shared NAT address, or an IPv6 /64 several clients share, can be banned by
//! one direct scanner. The ban decision reads client-sent
//! headers (`Sec-Fetch-*`, `Origin`, `Referer`): a client that sends them,
//! or a scanner that drives a real browser, is refused and recorded but not
//! banned. Browsers send `Sec-Fetch-*` only over HTTPS (and to `localhost`),
//! so over plain HTTP a link without a referrer still bans the person who
//! opens it.
//!
//! **Operator duties:** take the peer address from the socket or a trusted
//! proxy, choose trap paths your application never serves, and use network
//! controls for sustained abuse.

mod bans;
pub mod middleware;

pub use middleware::{
    DEFAULT_HONEYPOT_BAN_TTL, DEFAULT_MAX_HONEYPOT_BANS, HoneypotLayer, HoneypotService,
    HoneypotState, MAX_HONEYPOT_TRAP_PATHS,
};
