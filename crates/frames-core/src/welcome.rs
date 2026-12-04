//! Welcome screens: a third kind of showcase. A welcome screen is one screen that greets up to six
//! guests. Its guests are the showcase's sections (the section's title is the name, and `said` holds
//! the designation and company), so adding, ordering and deleting them works as for any section.

use crate::MediaId;
use serde::{Deserialize, Serialize};

pub const GUESTS_MAX: usize = 6;
/// A guest's name, designation or company.
pub const GUEST_MAX: usize = 40;
pub const HEADLINE_MAX: usize = 40;
pub const WELCOME_LINE_MAX: usize = 80;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WelcomeDesign {
    #[default]
    Spotlight,
    Split,
    Together,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Welcome {
    pub design: WelcomeDesign,
    /// `None` is the design's own headline, with the brand's name; typed words replace it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headline: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_logo: Option<MediaId>,
    /// The background picture; Together does not use one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<MediaId>,
}

impl Welcome {
    /// The headline shown, for a brand of this name (empty where there is no brand).
    pub fn headline_for(&self, brand: &str) -> String {
        if let Some(typed) = &self.headline {
            return typed.clone();
        }
        let brand = brand.trim();
        let named = |with: String, without: &str| {
            if brand.is_empty() {
                without.to_string()
            } else {
                with
            }
        };
        match self.design {
            WelcomeDesign::Spotlight => named(format!("Welcome to {brand}."), "Welcome."),
            WelcomeDesign::Split => named(format!("{brand} welcomes"), "We welcome"),
            WelcomeDesign::Together => named(
                format!("Your story, told by {brand}."),
                "Your story, told by us.",
            ),
        }
    }

    pub fn line_shown(&self) -> String {
        if let Some(typed) = &self.line {
            return typed.clone();
        }
        match self.design {
            WelcomeDesign::Spotlight => {
                "Step in. Here, every space tells a story, and today it's yours."
            }
            WelcomeDesign::Split => "Where space, story and technology come together, for you.",
            WelcomeDesign::Together => "We design spaces people remember. Let's begin with yours.",
        }
        .to_string()
    }

    pub fn clamp(&mut self) {
        for (words, max) in [
            (&mut self.headline, HEADLINE_MAX),
            (&mut self.line, WELCOME_LINE_MAX),
        ] {
            if let Some(words) = words {
                if let Some((end, _)) = words.char_indices().nth(max) {
                    words.truncate(end);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_follow_the_brand_until_typed() {
        let mut w = Welcome::default();
        assert_eq!(w.headline_for("Drava"), "Welcome to Drava.");
        w.design = WelcomeDesign::Split;
        assert_eq!(w.headline_for("White Tusker"), "White Tusker welcomes");
        w.design = WelcomeDesign::Together;
        assert_eq!(w.headline_for("Drava"), "Your story, told by Drava.");
        w.headline = Some("x".repeat(60));
        w.clamp();
        assert_eq!(w.headline_for("Drava").len(), HEADLINE_MAX);
    }
}
