//! Case studies and the feedback wall: two kinds of showcase. Their sections are ordinary showcase
//! sections with a few fields of their own, so everything else (attachments, touchpoints, screens,
//! preview) works on them as it does on any section.

use crate::Fact;
use serde::{Deserialize, Serialize};

/// What a showcase is for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShowKind {
    #[default]
    Products,
    CaseStudies,
    Feedback,
    Welcome,
}

pub const CASE_TITLE_MAX: usize = 40;
pub const CLIENT_MAX: usize = 40;
pub const LOCATION_MAX: usize = 60;
pub const CASE_BLOCK_MAX: usize = 200;
pub const RESULTS_MAX: usize = 3;
pub const RESULT_VALUE_MAX: usize = 8;
pub const RESULT_LABEL_MAX: usize = 40;
pub const QUOTE_MAX: usize = 200;
pub const QUOTE_BY_MAX: usize = 60;
/// A feedback card's name, designation and company.
pub const PERSON_MAX: usize = 40;
pub const FEEDBACK_MAX: usize = 200;
pub const QR_WORDS_MAX: usize = 40;
pub const LINK_MAX: usize = 300;
/// What the QR code holds while there is no form link.
pub const PLACEHOLDER_LINK: &str = "https://example.com/feedback";

fn cut(s: &mut String, max: usize) {
    if let Some((end, _)) = s.char_indices().nth(max) {
        s.truncate(end);
    }
}

/// What a case study says besides its title.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct CaseStudy {
    pub client: String,
    pub location: String,
    pub challenge: String,
    pub approach: String,
    pub solution: String,
    /// Key numbers: a value such as "40%" and what it counts.
    pub results: Vec<Fact>,
    pub quote: String,
    pub quote_by: String,
}

impl CaseStudy {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn clamp(&mut self) {
        cut(&mut self.client, CLIENT_MAX);
        cut(&mut self.location, LOCATION_MAX);
        cut(&mut self.challenge, CASE_BLOCK_MAX);
        cut(&mut self.approach, CASE_BLOCK_MAX);
        cut(&mut self.solution, CASE_BLOCK_MAX);
        self.results.truncate(RESULTS_MAX);
        for r in &mut self.results {
            cut(&mut r.value, RESULT_VALUE_MAX);
            cut(&mut r.label, RESULT_LABEL_MAX);
        }
        cut(&mut self.quote, QUOTE_MAX);
        cut(&mut self.quote_by, QUOTE_BY_MAX);
    }
}

/// What a feedback card says besides the person's name, which is the section's title.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Feedback {
    pub designation: String,
    pub company: String,
    pub words: String,
}

impl Feedback {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn clamp(&mut self) {
        cut(&mut self.designation, PERSON_MAX);
        cut(&mut self.company, PERSON_MAX);
        cut(&mut self.words, FEEDBACK_MAX);
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WallSpeed {
    #[default]
    Slow,
    Medium,
}

/// The feedback wall's own settings: how fast it moves and what stands beside its QR code.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct FeedbackWall {
    pub speed: WallSpeed,
    pub qr_title: String,
    pub qr_line: String,
    /// The form the QR code opens.
    pub link: String,
}

impl Default for FeedbackWall {
    fn default() -> Self {
        Self {
            speed: WallSpeed::default(),
            qr_title: "We'd love to know your experience".into(),
            qr_line: "Scan to share your thoughts".into(),
            link: String::new(),
        }
    }
}

impl FeedbackWall {
    /// What the QR code holds.
    pub fn target(&self) -> &str {
        match self.link.trim() {
            "" => PLACEHOLDER_LINK,
            link => link,
        }
    }

    pub fn clamp(&mut self) {
        cut(&mut self.qr_title, QR_WORDS_MAX);
        cut(&mut self.qr_line, QR_WORDS_MAX);
        cut(&mut self.link, LINK_MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_form_link_gives_the_placeholder_and_long_words_are_cut() {
        let mut wall = FeedbackWall::default();
        assert_eq!(wall.target(), PLACEHOLDER_LINK);
        assert!(wall.qr_title.chars().count() <= QR_WORDS_MAX);
        wall.link = "  https://forms.test/a ".into();
        assert_eq!(wall.target(), "https://forms.test/a");
        let mut case = CaseStudy {
            client: "é".repeat(50),
            results: vec![Fact::default(); 5],
            ..CaseStudy::default()
        };
        case.clamp();
        assert_eq!(
            (case.client.chars().count(), case.results.len()),
            (CLIENT_MAX, RESULTS_MAX)
        );
    }
}
