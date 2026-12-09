//! The styles of the words on cards: a kind of text for the whole block ("all the titles"), and
//! words styled inside one card (one bold word). Old cards have neither and look as they did.

use crate::{
    is_plain, paragraphs_of, words_of, Card, CardField, Deck, Paragraph, RunStyle, SmartBlock,
    TextStyle,
};
use uuid::Uuid;

impl CardField {
    /// The name the frame keeps styles and styled words under, and the views look them up by; the
    /// block's own words have none.
    pub fn style_name(self) -> Option<String> {
        Some(match self {
            Self::Label => "year".into(),
            Self::Title => "title".into(),
            Self::Text => "text".into(),
            Self::Subtitle => "subtitle".into(),
            Self::Body => "body".into(),
            Self::Points => "points".into(),
            Self::More => "more".into(),
            Self::Client => "client".into(),
            Self::Location => "location".into(),
            Self::Challenge => "challenge".into(),
            Self::Approach => "approach".into(),
            Self::Solution => "solution".into(),
            Self::ResultValue(i) => format!("result{i}.value"),
            Self::ResultLabel(i) => format!("result{i}.label"),
            Self::Quote => "quote".into(),
            Self::QuoteBy => "quote_by".into(),
            Self::Designation => "designation".into(),
            Self::Company => "company".into(),
            Self::Words => "words".into(),
            Self::Heading | Self::Headline | Self::Line | Self::QrTitle | Self::QrLine => {
                return None
            }
        })
    }
}

impl Card {
    /// The paragraphs of a field to draw or type in: its own styled ones while they still say what
    /// the words say, otherwise the plain lines.
    pub fn paragraphs(&self, field: CardField) -> Vec<Paragraph> {
        let words = self.words(field);
        let own = field
            .style_name()
            .and_then(|name| self.runs.get(&name))
            .filter(|p| words_of(p) == words);
        match own {
            Some(p) => p.clone(),
            None => paragraphs_of(&words),
        }
    }
}

impl SmartBlock {
    /// What the block says about the style of a field on a card: the kind's, then the card's own.
    pub fn card_style(&self, id: Uuid, field: CardField) -> TextStyle {
        let Some(name) = field.style_name() else {
            return TextStyle::default();
        };
        let mut style = self.role_styles.get(&name).copied();
        if let Some(own) = self.card(id).and_then(|c| c.styles.get(&name)) {
            style = Some(*own);
        }
        style.unwrap_or_default()
    }

    /// A change to a kind of text on every card (all the titles). `clear` and `paragraphs` undo,
    /// in the styled words of each card, what the change sets, so it shows everywhere.
    pub fn set_role_style(
        &mut self,
        field: CardField,
        f: impl Fn(&mut TextStyle),
        clear: fn(&mut RunStyle),
        paragraphs: fn(&mut Paragraph),
    ) {
        let Some(name) = field.style_name() else {
            return;
        };
        f(self.role_styles.entry(name.clone()).or_default());
        for card in &mut self.cards {
            // A card's own style would hide the change.
            if let Some(own) = card.styles.get_mut(&name) {
                f(own);
            }
            if let Some(paras) = card.runs.get_mut(&name) {
                for p in paras.iter_mut() {
                    paragraphs(p);
                    p.runs.iter_mut().for_each(|r| clear(&mut r.style));
                }
                if is_plain(paras) {
                    card.runs.remove(&name);
                }
            }
        }
    }
}

impl Deck {
    /// Keeps typed words with the styles inside them (they are dropped when nothing is styled).
    pub fn set_card_rich(&mut self, at: usize, id: Uuid, field: CardField, paras: Vec<Paragraph>) {
        self.set_card_words(at, id, field, words_of(&paras));
        let Some(name) = field.style_name() else {
            return;
        };
        self.change_card(at, id, |c| {
            if is_plain(&paras) {
                c.runs.remove(&name);
            } else {
                c.runs.insert(name, paras);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{apply, Pos};

    fn card(title: &str) -> Card {
        serde_json::from_value(serde_json::json!({
            "id": Uuid::new_v4(), "title": title
        }))
        .unwrap()
    }

    fn block(titles: &[&str]) -> SmartBlock {
        serde_json::from_value(serde_json::json!({
            "block": "showcase", "style": "grid",
            "cards": titles.iter().map(|t| serde_json::to_value(card(t)).unwrap()).collect::<Vec<_>>()
        }))
        .unwrap()
    }

    #[test]
    fn old_card_text_has_no_styles_and_draws_plain() {
        let b = block(&["One", "Two"]);
        assert!(b.role_styles.is_empty());
        for c in &b.cards {
            assert!(c.runs.is_empty() && c.styles.is_empty());
            assert!(is_plain(&c.paragraphs(CardField::Title)));
            assert_eq!(words_of(&c.paragraphs(CardField::Title)), c.title);
        }
        assert_eq!(
            b.card_style(b.cards[0].id, CardField::Title),
            TextStyle::default()
        );
        // And nothing new is written for them.
        let text = serde_json::to_string(&b).unwrap();
        assert!(!text.contains("role_styles") && !text.contains("runs"));
    }

    #[test]
    fn a_role_change_applies_to_every_card() {
        let mut b = block(&["One", "Two", "Three"]);
        b.set_role_style(
            CardField::Title,
            |s| s.bold = Some(true),
            |r| r.bold = None,
            |_| {},
        );
        for c in &b.cards {
            assert_eq!(b.card_style(c.id, CardField::Title).bold, Some(true));
            // Another kind of text is not touched.
            assert_eq!(b.card_style(c.id, CardField::Label).bold, None);
        }
    }

    #[test]
    fn a_bold_word_stays_on_its_card() {
        let mut b = block(&["Hello world", "Other card"]);
        let (first, second) = (b.cards[0].id, b.cards[1].id);
        let mut paras = b.cards[0].paragraphs(CardField::Title);
        apply(&mut paras, Pos::new(0, 6), Pos::new(0, 11), |r| {
            r.bold = Some(true)
        });
        // Typed into the first card only.
        b.cards[0].runs.insert("title".into(), paras.clone());
        assert_eq!(b.cards[0].paragraphs(CardField::Title), paras);
        assert!(!is_plain(&b.cards[0].paragraphs(CardField::Title)));
        assert!(is_plain(&b.cards[1].paragraphs(CardField::Title)));
        assert_eq!(b.cards[1].id, second);
        assert_ne!(first, second);
        // The words changed some other way: the styled ones are no longer the words.
        b.cards[0].title = "Changed".into();
        assert!(is_plain(&b.cards[0].paragraphs(CardField::Title)));
    }

    #[test]
    fn a_role_change_takes_the_same_setting_out_of_styled_words() {
        let mut b = block(&["Hello world", "Other"]);
        let mut paras = b.cards[0].paragraphs(CardField::Title);
        apply(&mut paras, Pos::new(0, 0), Pos::new(0, 5), |r| {
            r.bold = Some(false)
        });
        b.cards[0].runs.insert("title".into(), paras);
        b.set_role_style(
            CardField::Title,
            |s| s.bold = Some(true),
            |r| r.bold = None,
            |_| {},
        );
        // The word no longer says "not bold" by itself, so the whole title shows the change.
        assert!(b.cards[0].runs.is_empty());
    }
}
