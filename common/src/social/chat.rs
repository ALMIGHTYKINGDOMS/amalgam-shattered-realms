//! Chat channels, text and name filtering and the per-player rate limit.
//!
//! The server runs every filter and the rate limiter again before it relays a
//! message, so a modified client cannot skip them.

use crate::comp::ChatType;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;
use uuid::Uuid;

/// Longest chat message in characters.
pub const MAX_CHAT_CHARS: usize = 200;
/// Longest chat message in bytes.
pub const MAX_CHAT_BYTES: usize = 800;
/// Player name length bounds.
pub const MIN_NAME_CHARS: usize = 3;
pub const MAX_NAME_CHARS: usize = 16;
/// Local chat reaches players within this many blocks.
pub const LOCAL_CHAT_RANGE: f32 = 100.0;
/// Messages allowed per window for one player.
pub const CHAT_RATE_LIMIT: usize = 4;
/// Length of the rate limit window in seconds.
pub const CHAT_RATE_WINDOW_SECS: f32 = 5.0;
/// Longest report reason in characters.
pub const MAX_REPORT_CHARS: usize = 200;

/// The five text chat channels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SocialChannel {
    /// Nearby players in the same world.
    Local,
    /// All members of your party.
    Party,
    /// All your friends who are online.
    Friends,
    /// Every player in the world.
    World,
    /// Every player in the world, for trade talk.
    Trade,
}

impl SocialChannel {
    pub const ALL: [Self; 5] = [
        Self::Local,
        Self::Party,
        Self::Friends,
        Self::World,
        Self::Trade,
    ];

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|c| *c == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    /// Index of this channel in [`SocialChannel::ALL`].
    pub fn index(self) -> usize { Self::ALL.iter().position(|c| *c == self).unwrap_or(0) }

    pub fn name_key(self) -> &'static str {
        match self {
            Self::Local => "hud-social-channel-local",
            Self::Party => "hud-social-channel-party",
            Self::Friends => "hud-social-channel-friends",
            Self::World => "hud-social-channel-world",
            Self::Trade => "hud-social-channel-trade",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::Party => "Party",
            Self::Friends => "Friends",
            Self::World => "World",
            Self::Trade => "Trade",
        }
    }
}

impl Default for SocialChannel {
    fn default() -> Self {
        Self::Local
    }
}

/// Map a received chat line to its channel tab. `None` means a system line
/// (join/leave, command output, deaths) that is shown in the active tab.
pub fn channel_of(chat_type: &ChatType<String>) -> Option<SocialChannel> {
    match chat_type {
        ChatType::Say(_) | ChatType::NpcSay(_) | ChatType::Emote(_, _) => {
            Some(SocialChannel::Local)
        }
        ChatType::Group(_, _) | ChatType::GroupMeta(_) => Some(SocialChannel::Party),
        ChatType::Friends(_) => Some(SocialChannel::Friends),
        ChatType::World(_) => Some(SocialChannel::World),
        ChatType::Trade(_) => Some(SocialChannel::Trade),
        _ => None,
    }
}

/// Local chat only reaches players within [`LOCAL_CHAT_RANGE`].
pub fn local_chat_reaches(sender: vek::Vec3<f32>, receiver: vek::Vec3<f32>) -> bool {
    let finite = |v: vek::Vec3<f32>| v.x.is_finite() && v.y.is_finite() && v.z.is_finite();
    if !finite(sender) || !finite(receiver) {
        return false;
    }
    sender.distance_squared(receiver) <= LOCAL_CHAT_RANGE * LOCAL_CHAT_RANGE
}

/// Why a chat message was blocked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatReject {
    Empty,
    TooLong,
    ControlChars,
    HiddenChars,
    CommandPrefix,
    RateLimited,
}

impl ChatReject {
    /// Notice text shown to the player when their message is blocked.
    pub fn notice(self) -> &'static str {
        match self {
            Self::Empty => "Message blocked: the message is empty.",
            Self::TooLong => "Message blocked: the message is too long (200 characters at most).",
            Self::ControlChars => "Message blocked: control characters are not allowed.",
            Self::HiddenChars => {
                "Message blocked: hidden text direction characters are not allowed."
            }
            Self::CommandPrefix => "Message blocked: chat text cannot start with / or \\.",
            Self::RateLimited => "Message blocked: you are sending messages too fast.",
        }
    }
}

/// Why a player name was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameReject {
    Empty,
    TooShort,
    TooLong,
    BadChars,
    Profane,
    Reserved,
}

impl NameReject {
    pub fn notice(self) -> &'static str {
        match self {
            Self::Empty => "Name blocked: the name is empty.",
            Self::TooShort => "Name blocked: names need at least 3 characters.",
            Self::TooLong => "Name blocked: names can have at most 16 characters.",
            Self::BadChars => {
                "Name blocked: use letters, numbers, _ or - and start with a letter."
            }
            Self::Profane => "Name blocked: the name contains a blocked word.",
            Self::Reserved => "Name blocked: that name is reserved.",
        }
    }
}

/// Common blocked words. Matched on whole words after leet and repeat
/// normalization, never as a substring of a longer normal word.
const BLOCKED_WORDS: &[&str] = &[
    "arse",
    "arsehole",
    "ass",
    "asses",
    "asshole",
    "assholes",
    "bastard",
    "bastards",
    "bitch",
    "bitches",
    "bollocks",
    "bullshit",
    "cock",
    "cocks",
    "cunt",
    "cunts",
    "damn",
    "dick",
    "dicks",
    "faggot",
    "faggots",
    "fuck",
    "fucked",
    "fucker",
    "fuckers",
    "fucking",
    "fucks",
    "nigger",
    "niggers",
    "piss",
    "prick",
    "pricks",
    "pussy",
    "retard",
    "retarded",
    "shit",
    "shits",
    "shitty",
    "slut",
    "sluts",
    "twat",
    "twats",
    "wanker",
    "whore",
    "whores",
];

const RESERVED_NAMES: &[&str] = &[
    "admin",
    "administrator",
    "amalgam",
    "gm",
    "mod",
    "moderator",
    "official",
    "server",
    "system",
    "veloren",
];

fn leet_char(c: char) -> Option<char> {
    if c.is_ascii_alphabetic() {
        return Some(c.to_ascii_lowercase());
    }
    Some(match c {
        '0' => 'o',
        '1' => 'i',
        '3' => 'e',
        '4' => 'a',
        '5' => 's',
        '6' => 'g',
        '7' => 't',
        '8' => 'b',
        '9' => 'g',
        '@' => 'a',
        '$' => 's',
        '!' => 'i',
        _ => return None,
    })
}

fn normalize_word(token: &str) -> String {
    token.chars().filter_map(leet_char).collect()
}

fn collapse_runs(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if out.chars().last() != Some(c) {
            out.push(c);
        }
    }
    out
}

fn blocked_word_exact(word: &str) -> bool {
    BLOCKED_WORDS.iter().any(|w| *w == word)
}

/// True when one word (after leet and repeat normalization) is a blocked word.
pub fn word_is_blocked(token: &str) -> bool {
    let normalized = normalize_word(token);
    if normalized.len() < 3 {
        return false;
    }
    if blocked_word_exact(&normalized) {
        return true;
    }
    let collapsed = collapse_runs(&normalized);
    if collapsed != normalized && collapsed.len() >= 4 && blocked_word_exact(&collapsed) {
        return true;
    }
    false
}

/// True when text contains a blocked word anywhere between word separators.
pub fn contains_blocked_word(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '@' | '$' | '!'))
        .any(word_is_blocked)
}

/// Replace blocked words with asterisks of the same length.
pub fn mask_blocked_words(text: &str) -> String {
    text.split(' ')
        .map(|token| {
            let core_start = token
                .char_indices()
                .find(|(_, c)| leet_char(*c).is_some())
                .map(|(i, _)| i);
            let core_end = token
                .char_indices()
                .rev()
                .find(|(_, c)| leet_char(*c).is_some())
                .map(|(i, c)| i + c.len_utf8());
            match (core_start, core_end) {
                (Some(start), Some(end)) if start < end && word_is_blocked(&token[start..end]) => {
                    let prefix = &token[..start];
                    let suffix = &token[end..];
                    let stars: String = token[start..end].chars().map(|_| '*').collect();
                    format!("{prefix}{stars}{suffix}")
                }
                _ => token.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_hidden_char(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2069}'
            | '\u{FEFF}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// Filter and validate chat text before it is sent or relayed.
///
/// The returned text has its whitespace collapsed and blocked words masked.
/// `Err` carries the reason shown to the player as a blocked notice.
pub fn filter_chat_text(raw: &str) -> Result<String, ChatReject> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ChatReject::Empty);
    }
    if trimmed.chars().count() > MAX_CHAT_CHARS || trimmed.len() > MAX_CHAT_BYTES {
        return Err(ChatReject::TooLong);
    }
    let mut cleaned = String::with_capacity(trimmed.len());
    let mut last_was_space = false;
    for c in trimmed.chars() {
        if is_hidden_char(c) {
            return Err(ChatReject::HiddenChars);
        }
        if c.is_control() {
            if c.is_whitespace() {
                // Newlines and tabs become a single space.
                if !last_was_space {
                    cleaned.push(' ');
                    last_was_space = true;
                }
                continue;
            }
            return Err(ChatReject::ControlChars);
        }
        if c.is_whitespace() {
            if !last_was_space {
                cleaned.push(' ');
                last_was_space = true;
            }
            continue;
        }
        cleaned.push(c);
        last_was_space = false;
    }
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        return Err(ChatReject::Empty);
    }
    if cleaned.starts_with('/') || cleaned.starts_with('\\') {
        return Err(ChatReject::CommandPrefix);
    }
    if cleaned.chars().count() > MAX_CHAT_CHARS || cleaned.len() > MAX_CHAT_BYTES {
        return Err(ChatReject::TooLong);
    }
    Ok(mask_blocked_words(&cleaned))
}

/// Validate a player name: length, characters, no blocked words, not reserved.
pub fn validate_name(raw: &str) -> Result<String, NameReject> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(NameReject::Empty);
    }
    let len = name.chars().count();
    if len < MIN_NAME_CHARS {
        return Err(NameReject::TooShort);
    }
    if len > MAX_NAME_CHARS {
        return Err(NameReject::TooLong);
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap_or(' ');
    if !first.is_ascii_alphabetic() {
        return Err(NameReject::BadChars);
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(NameReject::BadChars);
    }
    if contains_blocked_word(name) {
        return Err(NameReject::Profane);
    }
    if RESERVED_NAMES.contains(&name.to_ascii_lowercase().as_str()) {
        return Err(NameReject::Reserved);
    }
    Ok(name.to_string())
}

/// Per-player sliding window rate limiter for chat messages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatRateLimiter {
    max_messages: usize,
    window_millis: u64,
    hits: BTreeMap<Uuid, Vec<u64>>,
}

impl ChatRateLimiter {
    pub fn new(max_messages: usize, window: Duration) -> Self {
        Self {
            max_messages: max_messages.max(1),
            window_millis: window.as_millis().min(u64::MAX as u128) as u64,
            hits: BTreeMap::new(),
        }
    }

    /// Limiter used for player chat: 4 messages every 5 seconds.
    pub fn social_default() -> Self {
        Self::new(
            CHAT_RATE_LIMIT,
            Duration::from_secs_f32(CHAT_RATE_WINDOW_SECS),
        )
    }

    /// Check and record one message at time `now` (for example elapsed time
    /// since the server started, or a virtual clock in tests).
    pub fn check(&mut self, who: Uuid, now: Duration) -> Result<(), ChatReject> {
        let now_ms = now.as_millis().min(u64::MAX as u128) as u64;
        let window = self.window_millis;
        let hits = self.hits.entry(who).or_default();
        hits.retain(|t| now_ms.saturating_sub(*t) < window);
        if hits.len() >= self.max_messages {
            return Err(ChatReject::RateLimited);
        }
        hits.push(now_ms);
        Ok(())
    }

    /// Messages still allowed for this player at `now`.
    pub fn remaining(&mut self, who: Uuid, now: Duration) -> usize {
        let now_ms = now.as_millis().min(u64::MAX as u128) as u64;
        let window = self.window_millis;
        let hits = self.hits.entry(who).or_default();
        hits.retain(|t| now_ms.saturating_sub(*t) < window);
        self.max_messages.saturating_sub(hits.len())
    }

    /// Drop players whose newest message is older than the window.
    pub fn cleanup(&mut self, now: Duration) {
        let now_ms = now.as_millis().min(u64::MAX as u128) as u64;
        let window = self.window_millis;
        self.hits.retain(|_, hits| {
            hits.retain(|t| now_ms.saturating_sub(*t) < window);
            !hits.is_empty()
        });
    }

    pub fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player_comm::Emote;
    use vek::Vec3;

    #[test]
    fn five_channels_in_order_with_keys() {
        assert_eq!(
            SocialChannel::ALL,
            [
                SocialChannel::Local,
                SocialChannel::Party,
                SocialChannel::Friends,
                SocialChannel::World,
                SocialChannel::Trade,
            ]
        );
        assert_eq!(SocialChannel::Trade.next(), SocialChannel::Local);
        let mut keys: Vec<_> = SocialChannel::ALL.iter().map(|c| c.name_key()).collect();
        keys.dedup();
        assert_eq!(keys.len(), 5);
    }

    #[test]
    fn chat_types_map_to_channel_tabs() {
        let uid = crate::uid::Uid::new();
        assert_eq!(
            channel_of(&ChatType::<String>::Say(uid)),
            Some(SocialChannel::Local)
        );
        assert_eq!(
            channel_of(&ChatType::<String>::Group(uid, "Party".into())),
            Some(SocialChannel::Party)
        );
        assert_eq!(
            channel_of(&ChatType::<String>::Friends(uid)),
            Some(SocialChannel::Friends)
        );
        assert_eq!(
            channel_of(&ChatType::<String>::World(uid)),
            Some(SocialChannel::World)
        );
        assert_eq!(
            channel_of(&ChatType::<String>::Trade(uid)),
            Some(SocialChannel::Trade)
        );
        assert_eq!(
            channel_of(&ChatType::<String>::Emote(uid, Emote::Wave)),
            Some(SocialChannel::Local)
        );
        assert_eq!(channel_of(&ChatType::<String>::Meta), None);
        assert_eq!(channel_of(&ChatType::<String>::CommandError), None);
    }

    #[test]
    fn local_chat_only_reaches_nearby_players() {
        let a = Vec3::new(0.0, 0.0, 0.0);
        assert!(local_chat_reaches(a, Vec3::new(90.0, 0.0, 0.0)));
        assert!(local_chat_reaches(a, Vec3::new(60.0, 80.0, 0.0))); // exactly 100
        assert!(!local_chat_reaches(a, Vec3::new(100.1, 0.0, 0.0)));
        assert!(!local_chat_reaches(a, Vec3::new(500.0, 0.0, 0.0)));
        assert!(!local_chat_reaches(Vec3::zero(), Vec3::new(f32::NAN, 0.0, 0.0)));
    }

    #[test]
    fn text_filter_blocks_bad_input_and_accepts_clean_text() {
        assert_eq!(filter_chat_text("   "), Err(ChatReject::Empty));
        assert_eq!(filter_chat_text("\n\t"), Err(ChatReject::Empty));
        let long = "a".repeat(MAX_CHAT_CHARS + 1);
        assert_eq!(filter_chat_text(&long), Err(ChatReject::TooLong));
        assert_eq!(filter_chat_text(&"a".repeat(MAX_CHAT_CHARS)).map(|s| s.len()), Ok(MAX_CHAT_CHARS));

        assert_eq!(filter_chat_text("hi\u{0000}there"), Err(ChatReject::ControlChars));
        assert_eq!(filter_chat_text("hi\u{001b}[31m"), Err(ChatReject::ControlChars));
        assert_eq!(filter_chat_text("hi\u{202E}there"), Err(ChatReject::HiddenChars));
        assert_eq!(filter_chat_text("hi\u{200B}there"), Err(ChatReject::HiddenChars));
        assert_eq!(filter_chat_text("/admin give"), Err(ChatReject::CommandPrefix));
        assert_eq!(filter_chat_text("\\oops"), Err(ChatReject::CommandPrefix));

        assert_eq!(
            filter_chat_text("  hello\n\nworld\tfriend  "),
            Ok("hello world friend".to_string())
        );
        assert_eq!(
            filter_chat_text("Meet me at 10/20 on the road?"),
            Ok("Meet me at 10/20 on the road?".to_string())
        );
    }

    #[test]
    fn profanity_is_masked_with_leet_and_stretched_forms() {
        assert_eq!(filter_chat_text("that is shit"), Ok("that is ****".to_string()));
        assert_eq!(filter_chat_text("shiiit happens"), Ok("**** happens".to_string()));
        assert_eq!(filter_chat_text("what the f u c k"), Ok("what the f u c k".to_string()));
        assert_eq!(filter_chat_text("you f*ck"), Ok("you f*ck".to_string()));
        assert_eq!(filter_chat_text("classic pass assignment"), Ok("classic pass assignment".to_string()));
        assert_eq!(filter_chat_text("5h1t!"), Ok("****!".to_string()));
        assert_eq!(filter_chat_text("B!tch please"), Ok("***** please".to_string()));
        assert_eq!(filter_chat_text("f4gg0t"), Ok("******".to_string()));
        assert!(filter_chat_text("bullshit").is_ok());
        assert_eq!(filter_chat_text("bullshit"), Ok("********".to_string()));
    }

    #[test]
    fn names_are_validated_for_length_chars_profanity_and_reserved() {
        assert_eq!(validate_name("Al"), Err(NameReject::TooShort));
        assert_eq!(validate_name(&"a".repeat(MAX_NAME_CHARS + 1)), Err(NameReject::TooLong));
        assert_eq!(validate_name("1Alice"), Err(NameReject::BadChars));
        assert_eq!(validate_name("Al ice"), Err(NameReject::BadChars));
        assert_eq!(validate_name("Al<script>"), Err(NameReject::BadChars));
        assert_eq!(validate_name("sh1thead"), Err(NameReject::Profane));
        assert_eq!(validate_name("Admin"), Err(NameReject::Reserved));
        assert_eq!(validate_name(""), Err(NameReject::Empty));
        assert_eq!(validate_name("  Alice_01 "), Ok("Alice_01".to_string()));
        assert_eq!(validate_name("Classic-Pass"), Ok("Classic-Pass".to_string()));
        // A blocked word inside a longer clean word is allowed.
        assert_eq!(validate_name("ClassAct"), Ok("ClassAct".to_string()));
    }

    #[test]
    fn rate_limit_allows_four_messages_per_window_per_player() {
        let alice = Uuid::from_u128(1);
        let bob = Uuid::from_u128(2);
        let mut limiter = ChatRateLimiter::social_default();
        let t = |secs: f32| Duration::from_secs_f32(secs);
        for i in 0..CHAT_RATE_LIMIT {
            assert_eq!(limiter.check(alice, t(i as f32 * 0.1)), Ok(()));
        }
        assert_eq!(limiter.check(alice, t(1.0)), Err(ChatReject::RateLimited));
        // Other players are not affected.
        assert_eq!(limiter.check(bob, t(1.0)), Ok(()));
        assert_eq!(limiter.remaining(alice, t(1.0)), 0);
        // Once the first message leaves the window, one more is allowed.
        assert_eq!(limiter.check(alice, t(CHAT_RATE_WINDOW_SECS)), Ok(()));
        assert_eq!(limiter.check(alice, t(CHAT_RATE_WINDOW_SECS)), Err(ChatReject::RateLimited));
        // After the window fully passes, all four slots are free again.
        assert_eq!(limiter.remaining(alice, t(CHAT_RATE_WINDOW_SECS + 1.0)), 4);
        limiter.cleanup(t(CHAT_RATE_WINDOW_SECS + 1.0));
        assert!(limiter.is_empty());
    }

    #[test]
    fn blocked_notices_explain_the_reason() {
        for reject in [
            ChatReject::Empty,
            ChatReject::TooLong,
            ChatReject::ControlChars,
            ChatReject::HiddenChars,
            ChatReject::CommandPrefix,
            ChatReject::RateLimited,
        ] {
            assert!(reject.notice().starts_with("Message blocked:"));
        }
        for reject in [
            NameReject::Empty,
            NameReject::TooShort,
            NameReject::TooLong,
            NameReject::BadChars,
            NameReject::Profane,
            NameReject::Reserved,
        ] {
            assert!(reject.notice().starts_with("Name blocked:"));
        }
    }
}
