//! The Play screen's server list: a short curated list of Indian Minecraft
//! servers, and the status ping that fills in each row's player count.
//!
//! The list itself is a snapshot, kept here in one place so it can be edited
//! without touching the drawing code: add or remove an [`IndiaServer`] row and
//! the Play screen follows. Player counts are never stored: every row pings its
//! server with the same status handshake the game's multiplayer list uses
//! (`horizon_client::net::ping`), so a count on screen is what that server
//! reported, and a server that does not answer reads as offline rather than a
//! made-up number.
//!
//! That same ping carries the server's own icon, a 64x64 PNG in base64. It is
//! decoded once per address on the ping's thread and kept here, so the row can
//! draw the server's real logo instead of the initials it falls back to while
//! the icon is missing.
//!
//! The addresses below come from public Indian server lists (a top-ten list
//! published in August 2025, cross-checked against the servers' own listing
//! pages). They are a starting point, not a promise: servers move, and this
//! list is meant to be replaced with the ones the community actually uses.
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// One row of the list.
pub struct IndiaServer {
    pub name: &'static str,
    /// `host` or `host:port`, exactly as the game's Direct Connect box takes it.
    pub address: &'static str,
    /// What the server is known for; the search box matches it as well.
    pub note: &'static str,
    /// Two letters for the row's tile, so a row reads without loading an icon.
    pub badge: &'static str,
}

/// The servers the Play screen lists under "India". A `static`, not a
/// `const`: rows borrow from it, and a const would hand out references to a
/// temporary copy.
pub static INDIA: [IndiaServer; 10] = [
    IndiaServer {
        name: "FireMC",
        address: "play.firemc.fun",
        note: "Lifesteal, survival and events",
        badge: "FM",
    },
    IndiaServer {
        name: "DG Network",
        address: "play.dgnetwork.in",
        note: "BedWars, SMP and KitPvP",
        badge: "DG",
    },
    IndiaServer {
        name: "UniversalMC",
        address: "universalmc.fun",
        note: "Earth, economy and survival",
        badge: "UM",
    },
    IndiaServer {
        name: "ND Network",
        address: "play.ndnetwork.in:7277",
        note: "Minigames, parkour and lifesteal",
        badge: "ND",
    },
    IndiaServer {
        name: "MCIndia Network",
        address: "play.mcindia.net",
        note: "Skyblock, OneBlock and BedWars",
        badge: "MI",
    },
    IndiaServer {
        name: "Indian MC",
        address: "indianmc.in",
        note: "SMP, arena and anarchy",
        badge: "IN",
    },
    IndiaServer {
        name: "AcentraMC",
        address: "play.acentramc.com",
        note: "Survival and PvP",
        badge: "AC",
    },
    IndiaServer {
        name: "CrazyMC",
        address: "mp.crazymc.net",
        note: "Minigames and survival",
        badge: "CM",
    },
    IndiaServer {
        name: "GoldenElytra",
        address: "goldenelytra.fun",
        note: "Lifesteal and events",
        badge: "GE",
    },
    IndiaServer {
        name: "BlitzMC",
        address: "blitzmc.fun",
        note: "PvP and practice",
        badge: "BM",
    },
];

/// How long a ping result is trusted before the row pings again.
const FRESH: Duration = Duration::from_secs(300);
/// How long a single status ping may take before the row reads as offline.
const TIMEOUT: Duration = Duration::from_secs(4);
/// A ping that has been in flight this long is treated as lost.
const LOST: Duration = Duration::from_secs(12);

/// What one row knows about its server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    /// Not pinged yet, or the last answer is stale.
    #[default]
    Unknown,
    /// A ping is out.
    Pinging,
    /// The server answered. Counts are `None` when it sent no `players` object.
    Online {
        online: Option<i64>,
        max: Option<i64>,
    },
    /// No answer within [`TIMEOUT`].
    Offline,
}

impl Status {
    /// The row's player column: `666 / 2,000`, `—`, `…` or `offline`.
    pub fn players_label(self) -> String {
        match self {
            Self::Online {
                online: Some(online),
                max: Some(max),
            } => format!("{} / {}", thousands(online), thousands(max)),
            Self::Online { .. } => "—".into(),
            Self::Pinging => "…".into(),
            Self::Offline => "offline".into(),
            Self::Unknown => "—".into(),
        }
    }
}

/// `2000` -> `2,000`, so a count reads at a glance.
fn thousands(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// Whether a row survives the search box: its name, its address, or its note.
pub fn matches(server: &IndiaServer, query: &str) -> bool {
    let query = query.trim().to_ascii_lowercase();
    query.is_empty()
        || server.name.to_ascii_lowercase().contains(&query)
        || server.address.to_ascii_lowercase().contains(&query)
        || server.note.to_ascii_lowercase().contains(&query)
}

/// Whether what was typed looks like an address to join rather than a search:
/// a dot with no spaces, the same shape the game's Direct Connect accepts.
pub fn looks_like_address(query: &str) -> bool {
    let query = query.trim();
    !query.is_empty()
        && !query.contains(char::is_whitespace)
        && query.contains('.')
        && query.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_')
        })
}

/// A server's own icon: 64x64 RGBA, decoded from the base64 PNG its status
/// ping sent. Shared by `Arc`, so a frame clones a pointer and never the pixels.
pub type Icon = Arc<Vec<u8>>;

/// The most icons kept. The list is ten rows; the cap is what stops a longer
/// list, or a refresh of a different one, from growing the cache without bound.
const MAX_ICONS: usize = 16;

/// `FaviconTexture.upload`: a PNG of exactly 64x64 pixels, else no icon. Run
/// once per address, on the ping's own thread, so drawing only reads finished
/// pixels and never decodes an image.
fn icon_pixels(png: &[u8]) -> Option<Icon> {
    horizon_client::hud::decode_bytes(png)
        .ok()
        .filter(|(w, h, _)| *w == 64 && *h == 64)
        .map(|(_, _, pixels)| Arc::new(pixels))
}

/// The pings behind the list. Cheap to keep for the life of the launcher: it
/// holds one map of answers and spawns a thread per stale row.
pub struct Browser {
    /// `address -> (status, when that status was set)`.
    answers: Arc<Mutex<HashMap<&'static str, (Status, Instant)>>>,
    /// `address -> the icon its ping sent`, `None` for a server that answered
    /// without a usable one. An address is decoded once: a later ping of the
    /// same server keeps the pixels already here.
    icons: Arc<Mutex<HashMap<&'static str, Option<Icon>>>>,
}

impl Default for Browser {
    fn default() -> Self {
        Self::new()
    }
}

impl Browser {
    pub fn new() -> Self {
        Self {
            answers: Arc::new(Mutex::new(HashMap::new())),
            icons: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// The icon this server's last ping carried, or `None` while it has none:
    /// no answer yet, a server that sends no favicon, or a ping still out. The
    /// row draws its initials badge for `None`.
    pub fn icon(&self, address: &str) -> Option<Icon> {
        self.icons
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(address)
            .cloned()
            .flatten()
    }

    /// The row's status as of now, without pinging.
    pub fn status(&self, address: &str) -> Status {
        let answers = self.answers.lock().unwrap_or_else(|e| e.into_inner());
        let Some((status, at)) = answers.get(address) else {
            return Status::Unknown;
        };
        // A ping that never came back stops blocking the row.
        if *status == Status::Pinging && at.elapsed() > LOST {
            return Status::Unknown;
        }
        if matches!(status, Status::Online { .. } | Status::Offline)
            && at.elapsed() > FRESH
        {
            return Status::Unknown;
        }
        *status
    }

    /// Forgets every answer, so the next [`refresh`](Self::refresh) pings again.
    pub fn forget(&self) {
        self.answers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// Starts a ping for each listed server that has no fresh answer. Safe to
    /// call every frame: it only spawns threads for rows that need one.
    pub fn refresh(&self) {
        for server in &INDIA {
            if self.status(server.address) != Status::Unknown {
                continue;
            }
            let address = server.address;
            {
                let mut answers = self.answers.lock().unwrap_or_else(|e| e.into_inner());
                answers.insert(address, (Status::Pinging, Instant::now()));
            }
            let answers = self.answers.clone();
            let icons = self.icons.clone();
            let spawned = std::thread::Builder::new()
                .name("horizon-server-ping".into())
                .spawn(move || {
                    let (status, favicon) = ping(address);
                    answers
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(address, (status, Instant::now()));
                    // The icon is decoded here, off the drawing thread, and
                    // only for a server that has none yet.
                    if let Some(png) = favicon {
                        let mut icons = icons.lock().unwrap_or_else(|e| e.into_inner());
                        let have_pixels = matches!(icons.get(address), Some(Some(_)));
                        if !have_pixels && icons.len() < MAX_ICONS {
                            icons.insert(address, icon_pixels(&png));
                        }
                    }
                });
            if spawned.is_err() {
                // No thread: leave the row unknown so a later frame tries again.
                let mut answers = self.answers.lock().unwrap_or_else(|e| e.into_inner());
                answers.remove(address);
            }
        }
    }
}

/// One status handshake, read the way the multiplayer list reads it: the
/// players object for the count, and the base64 PNG in `favicon` for the icon.
fn ping(address: &'static str) -> (Status, Option<Vec<u8>>) {
    match horizon_client::net::ping(address, TIMEOUT) {
        Ok((json, _)) => {
            let players = json.get("players").and_then(|p| p.as_object());
            let count = |key: &str| {
                players
                    .and_then(|p| p.get(key))
                    .and_then(serde_json::Value::as_i64)
            };
            let status = Status::Online {
                online: count("online"),
                max: count("max"),
            };
            (status, horizon_client::multiplayer::favicon_bytes(&json))
        }
        Err(_) => (Status::Offline, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_with_separators() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(2000), "2,000");
        assert_eq!(thousands(1234567), "1,234,567");
        assert_eq!(thousands(-2000), "-2,000");
    }

    #[test]
    fn a_row_is_found_by_name_address_or_note() {
        let server = &INDIA[0];
        assert!(matches(server, ""));
        assert!(matches(server, "fire"));
        assert!(matches(server, "FIREMC.FUN"));
        assert!(matches(server, "lifesteal"));
        assert!(!matches(server, "hypixel"));
    }

    #[test]
    fn an_address_is_not_a_search() {
        assert!(looks_like_address("play.example.net"));
        assert!(looks_like_address("play.example.net:25565"));
        assert!(looks_like_address(" 10.0.0.2 "));
        assert!(!looks_like_address(""));
        assert!(!looks_like_address("survival india"));
        assert!(!looks_like_address("firemc"));
        assert!(!looks_like_address("play.example.net/join"));
    }

    #[test]
    fn a_fresh_answer_is_used_and_a_stale_one_is_not() {
        let browser = Browser::new();
        assert_eq!(browser.status("play.firemc.fun"), Status::Unknown);
        {
            let mut answers = browser.answers.lock().unwrap();
            answers.insert(
                "play.firemc.fun",
                (
                    Status::Online {
                        online: Some(5),
                        max: Some(10),
                    },
                    Instant::now(),
                ),
            );
        }
        assert_eq!(
            browser.status("play.firemc.fun"),
            Status::Online {
                online: Some(5),
                max: Some(10)
            }
        );
        {
            let mut answers = browser.answers.lock().unwrap();
            answers.insert(
                "play.firemc.fun",
                (
                    Status::Online {
                        online: Some(5),
                        max: Some(10),
                    },
                    Instant::now() - FRESH - Duration::from_secs(1),
                ),
            );
        }
        assert_eq!(browser.status("play.firemc.fun"), Status::Unknown);
    }

    #[test]
    fn a_lost_ping_stops_blocking_its_row() {
        let browser = Browser::new();
        {
            let mut answers = browser.answers.lock().unwrap();
            answers.insert("play.firemc.fun", (Status::Pinging, Instant::now() - LOST));
        }
        assert_eq!(browser.status("play.firemc.fun"), Status::Unknown);
    }

    #[test]
    fn the_labels_a_row_can_show() {
        assert_eq!(
            Status::Online {
                online: Some(666),
                max: Some(2000)
            }
            .players_label(),
            "666 / 2,000"
        );
        assert_eq!(Status::Offline.players_label(), "offline");
        assert_eq!(Status::Pinging.players_label(), "…");
        assert_eq!(Status::Unknown.players_label(), "—");
    }
}
