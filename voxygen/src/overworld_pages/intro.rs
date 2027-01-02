//! Opening story intro. It plays while the game loads, never slows a fast
//! load, can be skipped with Esc at any time, and can be skipped with the
//! Skip action as soon as loading is done. It ends on the main menu.

/// One story card of the opening.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoryCard {
    pub title: &'static str,
    pub body: &'static str,
}

/// Four short cards about the shattering of the realms.
pub const STORY_CARDS: [StoryCard; 4] = [
    StoryCard {
        title: "The realms were one",
        body: "Before the fracture, the kingdoms shared one sky, one sea and one road.\nCaravans moved between hearth and harbour without a border in sight.",
    },
    StoryCard {
        title: "The Seam tore",
        body: "Then the Seam split. Mountains rose where rivers ran, and old allies\nwoke on opposite sides of a wound that would not close.",
    },
    StoryCard {
        title: "Shards drifted apart",
        body: "Each shattered realm kept a piece of the old world: a forge, a forest,\na fleet, a crown. Memory became the only map that still fit.",
    },
    StoryCard {
        title: "You wake in the overworld",
        body: "Gather what the fall scattered. Build across the broken ground.\nFind the roads between the realms before the dark finds them first.",
    },
];

/// Seconds each story card stays fully readable.
pub const CARD_SECONDS: f32 = 3.2;
/// Fade time between cards.
pub const CARD_FADE: f32 = 0.45;
/// A load that finishes faster than this closes the intro at once, so a fast
/// load never waits for the story.
pub const FAST_LOAD_SECONDS: f32 = 0.8;

/// Why the intro closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroEnd {
    Esc,
    SkipAfterLoad,
    StoryFinished,
    FastLoad,
}

/// Plain intro state machine.
#[derive(Clone, Debug)]
pub struct IntroModel {
    elapsed: f32,
    card_seconds: f32,
    loading_progress: f32,
    loading_done: bool,
    ended: Option<IntroEnd>,
}

impl Default for IntroModel {
    fn default() -> Self { Self::new() }
}

impl IntroModel {
    pub fn new() -> Self {
        Self {
            elapsed: 0.0,
            card_seconds: CARD_SECONDS,
            loading_progress: 0.0,
            loading_done: false,
            ended: None,
        }
    }

    /// Test helper: make cards shorter or longer.
    pub fn with_card_seconds(mut self, seconds: f32) -> Self {
        self.card_seconds = seconds.max(0.1);
        self
    }

    pub fn elapsed(&self) -> f32 { self.elapsed }
    pub fn loading_progress(&self) -> f32 { self.loading_progress }
    pub fn loading_done(&self) -> bool { self.loading_done }
    pub fn is_ended(&self) -> bool { self.ended.is_some() }
    pub fn end_reason(&self) -> Option<IntroEnd> { self.ended }

    pub fn story_duration(&self) -> f32 { self.card_seconds * STORY_CARDS.len() as f32 }
    pub fn story_finished(&self) -> bool { self.elapsed >= self.story_duration() }

    /// Skip is allowed as soon as loading is done. Esc works at any time.
    pub fn skip_enabled(&self) -> bool { self.loading_done && !self.is_ended() }

    /// Advance one frame. Loading reports progress in 0..1 and a done flag.
    pub fn tick(&mut self, dt: f32, progress: f32, done: bool) {
        if self.is_ended() {
            return;
        }
        self.elapsed += dt.max(0.0);
        self.loading_progress = self.loading_progress.max(progress.clamp(0.0, 1.0));
        if done {
            self.loading_done = true;
            self.loading_progress = 1.0;
        }
        if !self.loading_done {
            return;
        }
        // Never slow a fast load: close at once when loading ends early.
        if self.elapsed <= FAST_LOAD_SECONDS && self.elapsed < self.story_duration() {
            self.ended = Some(IntroEnd::FastLoad);
        } else if self.story_finished() {
            self.ended = Some(IntroEnd::StoryFinished);
        }
    }

    /// Esc closes the intro at any time.
    pub fn on_esc(&mut self) {
        if !self.is_ended() {
            self.ended = Some(IntroEnd::Esc);
        }
    }

    /// Skip action: only works once loading is done. Returns true if it closed.
    pub fn on_skip(&mut self) -> bool {
        if self.loading_done && !self.is_ended() {
            self.ended = Some(IntroEnd::SkipAfterLoad);
            true
        } else {
            false
        }
    }

    pub fn card_index(&self) -> usize {
        ((self.elapsed / self.card_seconds) as usize).min(STORY_CARDS.len() - 1)
    }

    pub fn card(&self) -> StoryCard { STORY_CARDS[self.card_index()] }

    /// Opacity of the current card, 0..1, with a short fade at both ends.
    pub fn card_alpha(&self) -> f32 {
        let local = self.elapsed % self.card_seconds;
        let fade_in = (local / CARD_FADE).clamp(0.0, 1.0);
        let fade_out = ((self.card_seconds - local) / CARD_FADE).clamp(0.0, 1.0);
        fade_in.min(fade_out)
    }

    /// Wrapped body lines for the current card, each at most `max_chars` wide.
    pub fn card_lines(&self, max_chars: usize) -> Vec<String> { wrap_text(self.card().body, max_chars) }
}

/// Wrap text at word boundaries. Explicit newlines start a new line.
pub fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(8);
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > max_chars {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    lines
}

/// Text shown on the skip control.
pub fn skip_label(loading_done: bool) -> &'static str {
    if loading_done {
        "Continue to the main menu  [Enter]"
    } else {
        "Loading ...  [Esc to skip]"
    }
}

/// Status line under the story card.
pub fn status_line(model: &IntroModel) -> String {
    if model.loading_done {
        "Ready. Press Enter or click to skip.".to_string()
    } else {
        format!("Loading {}%  -  Esc skips", (model.loading_progress * 100.0).round() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn story_plays_while_loading_and_holds_when_loading_is_slow() {
        let mut m = IntroModel::new();
        m.tick(1.0, 0.2, false);
        assert!(!m.is_ended());
        assert_eq!(m.card_index(), 0);
        // Story runs past its end while loading is still going: hold, do not end.
        for _ in 0..40 {
            m.tick(1.0, 0.5, false);
        }
        assert!(m.story_finished());
        assert!(!m.is_ended());
        assert_eq!(m.card_index(), STORY_CARDS.len() - 1);
        // Loading finishes -> story already over -> ends.
        m.tick(0.1, 1.0, true);
        assert!(m.is_ended());
        assert_eq!(m.end_reason(), Some(IntroEnd::StoryFinished));
    }

    #[test]
    fn fast_load_closes_intro_without_waiting_for_story() {
        let mut m = IntroModel::new();
        m.tick(0.1, 0.8, false);
        assert!(!m.is_ended());
        m.tick(0.05, 1.0, true);
        assert!(m.is_ended());
        assert_eq!(m.end_reason(), Some(IntroEnd::FastLoad));
        assert!(m.elapsed() <= FAST_LOAD_SECONDS);
    }

    #[test]
    fn esc_skips_at_any_time_even_before_loading_done() {
        let mut m = IntroModel::new();
        m.tick(0.2, 0.1, false);
        m.on_esc();
        assert!(m.is_ended());
        assert_eq!(m.end_reason(), Some(IntroEnd::Esc));
        // Ticks after the end change nothing.
        m.tick(5.0, 1.0, true);
        assert_eq!(m.end_reason(), Some(IntroEnd::Esc));
    }

    #[test]
    fn skip_only_works_once_loading_is_done() {
        let mut m = IntroModel::new();
        m.tick(2.0, 0.4, false);
        assert!(!m.skip_enabled());
        assert!(!m.on_skip());
        assert!(!m.is_ended());
        assert_eq!(skip_label(false), "Loading ...  [Esc to skip]");
        m.tick(0.1, 1.0, true);
        assert!(m.skip_enabled(), "slow load is done after grace, stays open for skip");
        assert!(m.on_skip());
        assert_eq!(m.end_reason(), Some(IntroEnd::SkipAfterLoad));
        assert!(skip_label(true).contains("main menu"));
    }

    #[test]
    fn slow_load_stays_open_until_skip_or_story_end() {
        let mut m = IntroModel::new();
        for _ in 0..10 {
            m.tick(0.5, 0.9, false);
        }
        m.tick(0.01, 1.0, true);
        assert!(!m.is_ended(), "slow load gives the player the skip choice");
        assert!(m.skip_enabled());
        // Story still ahead; ends when story finishes.
        let mut guard = 0;
        while !m.is_ended() && guard < 100 {
            m.tick(0.5, 1.0, true);
            guard += 1;
        }
        assert_eq!(m.end_reason(), Some(IntroEnd::StoryFinished));
    }

    #[test]
    fn cards_cycle_in_order_with_fade() {
        let mut m = IntroModel::new().with_card_seconds(3.2);
        assert_eq!(m.card_index(), 0);
        assert_eq!(m.card(), STORY_CARDS[0]);
        assert!(m.card_alpha() < 0.5, "fade in at start");
        m.tick(1.6, 0.0, false);
        assert!(m.card_alpha() > 0.95, "full opacity in card middle");
        for _ in 0..10 {
            m.tick(1.6, 0.0, false);
        }
        assert!(m.card_index() >= 3);
        assert_eq!(m.card(), STORY_CARDS[3]);
    }

    #[test]
    fn story_text_wraps_without_cutting_words_or_lines() {
        for card in STORY_CARDS {
            let lines = wrap_text(card.body, 60);
            assert!(lines.len() >= 2, "card '{}' should wrap", card.title);
            for line in &lines {
                assert!(line.chars().count() <= 60, "line too long: {line}");
                assert!(!line.starts_with(' ') && !line.ends_with(' '));
            }
            let joined: String = lines.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
            let original: Vec<&str> = card.body.split_whitespace().collect();
            let wrapped: Vec<&str> = joined.split_whitespace().collect();
            assert_eq!(original, wrapped, "text must not be cut");
        }
    }

    #[test]
    fn long_unbroken_word_is_not_cut_off() {
        let lines = wrap_text("Short supercalifragilisticexpialidocious tail", 12);
        assert!(lines.iter().any(|l| l.contains("supercalifragilisticexpialidocious")));
    }

    #[test]
    fn status_line_names_progress_then_ready() {
        let mut m = IntroModel::new();
        m.tick(0.0, 0.42, false);
        assert!(status_line(&m).contains("42%"));
        m.tick(1.0, 1.0, true);
        assert!(status_line(&m).contains("Ready"));
    }
}
