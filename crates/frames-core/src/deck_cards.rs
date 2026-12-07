//! Editing the cards of a timeline or showcase on a deck: their words, adding, copying, moving and
//! removing them, the slides they lead to, and the block's filters.

use crate::{
    join_body, split_body, Card, Deck, Detail, Filter, FilterId, Link, ShowcaseStyle, Slide,
    SlideElement, SlideKind, SmartBlock, TextRole,
};
use uuid::Uuid;

/// A card's piece of text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardField {
    Label,
    Title,
    Text,
    Subtitle,
    Body,
    /// A folder's two halves of the body.
    Points,
    More,
}

impl CardField {
    /// From the name the views mark their words with.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "Year" => Self::Label,
            "Title" => Self::Title,
            "Text" => Self::Text,
            "Subtitle" => Self::Subtitle,
            "Body" => Self::Body,
            "Points" => Self::Points,
            "More" => Self::More,
            _ => return None,
        })
    }

    pub fn limit(self) -> usize {
        match self {
            Self::Label => 24,
            Self::Title => 60,
            Self::Text => 80,
            Self::Subtitle => 100,
            Self::Body => 1200,
            Self::Points => 400,
            Self::More => 800,
        }
    }

    pub fn multiline(self) -> bool {
        matches!(self, Self::Body | Self::Points | Self::More)
    }
}

impl Card {
    pub fn words(&self, field: CardField) -> String {
        let open = self.open.as_deref();
        let of_open = |f: fn(&Detail) -> &String| open.map(|d| f(d).clone()).unwrap_or_default();
        match field {
            CardField::Label => self.label.clone(),
            CardField::Title => self.title.clone(),
            // Without a short line of its own, a card shows the subtitle.
            CardField::Text if self.text.is_empty() => of_open(|d| &d.subtitle),
            CardField::Text => self.text.clone(),
            // On a closed card it is the short line.
            CardField::Subtitle if open.is_none() => self.text.clone(),
            CardField::Subtitle => of_open(|d| &d.subtitle),
            CardField::Body => of_open(|d| &d.body),
            CardField::Points => split_body(&of_open(|d| &d.body)).0,
            CardField::More => split_body(&of_open(|d| &d.body)).1,
        }
    }

    fn set_words(&mut self, field: CardField, words: String) {
        match field {
            CardField::Label => self.label = words,
            CardField::Title => {
                if let Some(open) = &mut self.open {
                    open.title = words.clone();
                }
                self.title = words;
            }
            CardField::Text => self.text = words,
            CardField::Subtitle if self.open.is_none() => self.text = words,
            _ => {
                let Some(open) = &mut self.open else {
                    return;
                };
                let (points, more) = split_body(&open.body);
                match field {
                    CardField::Subtitle => open.subtitle = words,
                    CardField::Body => open.body = words,
                    CardField::Points => open.body = join_body(&words, &more),
                    _ => open.body = join_body(&points, &words),
                }
            }
        }
    }
}

impl SmartBlock {
    /// Strips and Folders open in place; the cards of the other styles lead to slides.
    pub fn opens_in_place(&self) -> bool {
        matches!(
            self.view,
            crate::BlockView::Showcase {
                style: ShowcaseStyle::Strips | ShowcaseStyle::Folders
            }
        )
    }

    pub fn card(&self, id: Uuid) -> Option<&Card> {
        self.cards.iter().find(|c| c.id == id)
    }
}

impl Slide {
    /// The timeline or showcase on this slide.
    pub fn block(&self) -> Option<&SmartBlock> {
        self.elements.iter().find_map(|e| match &e.kind {
            SlideKind::Block(block) => Some(block.as_ref()),
            _ => None,
        })
    }

    pub fn block_mut(&mut self) -> Option<&mut SmartBlock> {
        self.elements.iter_mut().find_map(|e| match &mut e.kind {
            SlideKind::Block(block) => Some(block.as_mut()),
            _ => None,
        })
    }
}

const NEW_TITLE: &str = "New section";

impl Deck {
    fn block_at(&mut self, at: usize) -> Option<&mut SmartBlock> {
        self.slides.get_mut(at)?.block_mut()
    }

    fn card_at(&mut self, at: usize, id: Uuid) -> Option<&mut Card> {
        self.block_at(at)?.cards.iter_mut().find(|c| c.id == id)
    }

    /// A new card at `index` of the block on the slide at `at`.
    pub fn add_card(&mut self, at: usize, index: usize) -> Option<Uuid> {
        let block = self.block_at(at)?;
        let id = Uuid::new_v4();
        let count = block.cards.len();
        // Numbered steps go on being numbered.
        let label = match block.cards.last() {
            Some(c) if c.label.starts_with("Step ") => format!("Step {}", count + 1),
            _ => String::new(),
        };
        let open = block.opens_in_place().then(|| {
            Box::new(Detail {
                title: NEW_TITLE.into(),
                ..Detail::default()
            })
        });
        let card = Card {
            id,
            label,
            title: NEW_TITLE.into(),
            text: String::new(),
            cover: None,
            rotate: 0,
            focus: Default::default(),
            marker: Default::default(),
            colour: Some(count as u32),
            filters: Vec::new(),
            styles: Default::default(),
            link: None,
            open,
        };
        block.cards.insert(index.min(count), card);
        Some(id)
    }

    /// A copy right after it. A slide it leads to is copied too, so each card keeps its own.
    pub fn duplicate_card(&mut self, at: usize, id: Uuid) -> Option<Uuid> {
        let here = self.slides.get(at)?.id;
        let block = self.block_at(at)?;
        let index = block.cards.iter().position(|c| c.id == id)?;
        let mut copy = block.cards[index].clone();
        copy.id = Uuid::new_v4();
        let new = copy.id;
        if let Some(Link::Slide(to)) = copy.link {
            if let Some(from) = self.slides.iter().position(|s| s.id == to && s.id != here) {
                let made = self.duplicate_slide(from);
                copy.link = Some(Link::Slide(self.slides[made].id));
            }
        }
        let at = self.slides.iter().position(|s| s.id == here)?;
        self.block_at(at)?.cards.insert(index + 1, copy);
        Some(new)
    }

    /// Takes the card away; a slide it led to stays.
    pub fn remove_card(&mut self, at: usize, id: Uuid) {
        if let Some(block) = self.block_at(at) {
            block.cards.retain(|c| c.id != id);
        }
    }

    /// Moves a card to the place another has now.
    pub fn move_card(&mut self, at: usize, id: Uuid, onto: Uuid) {
        let Some(block) = self.block_at(at) else {
            return;
        };
        let place = |c: &[Card], id| c.iter().position(|c| c.id == id);
        let (Some(from), Some(to)) = (place(&block.cards, id), place(&block.cards, onto)) else {
            return;
        };
        let card = block.cards.remove(from);
        block.cards.insert(to, card);
    }

    pub fn change_card(&mut self, at: usize, id: Uuid, f: impl FnOnce(&mut Card)) {
        if let Some(card) = self.card_at(at, id) {
            f(card);
        }
    }

    /// Keeps typed words. A new title also renames the card's slide, where the two still matched.
    pub fn set_card_words(&mut self, at: usize, id: Uuid, field: CardField, words: String) {
        let Some(card) = self.card_at(at, id) else {
            return;
        };
        let (was, link) = (card.title.clone(), card.link);
        card.set_words(field, words.clone());
        let (CardField::Title, Some(Link::Slide(to))) = (field, link) else {
            return;
        };
        if let Some(slide) = self.slides.iter_mut().find(|s| s.id == to) {
            if slide.name == was && !words.is_empty() {
                slide.name = words.clone();
            }
            for e in &mut slide.elements {
                if let SlideKind::Text { text, role, .. } = &mut e.kind {
                    if *role == TextRole::Title && *text == was {
                        *text = words.clone();
                    }
                }
            }
        }
    }

    /// A slide for the card, laid out like the other cards' slides, and the card linked to it.
    pub fn add_card_slide(&mut self, at: usize, id: Uuid) {
        let Some(block) = self.slides.get(at).and_then(Slide::block) else {
            return;
        };
        let Some(card) = block.card(id).cloned() else {
            return;
        };
        let here = self.slides[at].id;
        let sections: Vec<usize> = block
            .cards
            .iter()
            .filter_map(|c| match c.link {
                Some(Link::Slide(to)) if to != here => self.slides.iter().position(|s| s.id == to),
                _ => None,
            })
            .collect();
        let title = if card.title.is_empty() {
            NEW_TITLE.to_string()
        } else {
            card.title.clone()
        };
        let mut elements: Vec<SlideElement> = match sections.first() {
            // Its way back, logo and headings; the words and pictures are this card's own.
            Some(like) => self.slides[*like]
                .elements
                .iter()
                .filter_map(|e| {
                    let mut e = e.clone();
                    match &mut e.kind {
                        SlideKind::Logo => {}
                        SlideKind::Button { .. } => {}
                        SlideKind::Slider { media } => media.clear(),
                        SlideKind::Text { text, role, .. } => match role {
                            TextRole::Title => *text = title.clone(),
                            TextRole::Label => *text = card.label.clone(),
                            TextRole::Subtitle | TextRole::Body => text.clear(),
                            _ => return None,
                        },
                        _ => return None,
                    }
                    Some(e)
                })
                .collect(),
            None => self.plain_section(&title),
        };
        for e in &mut elements {
            e.id = Uuid::new_v4();
            e.group = None;
        }
        let slide = Slide {
            id: Uuid::new_v4(),
            name: title,
            welcome_loop: false,
            background: None,
            elements,
        };
        let to = slide.id;
        let after = sections.into_iter().max().unwrap_or(at).max(at);
        self.slides.insert(after + 1, slide);
        // The slide shown is before the new one, so it has not moved.
        self.change_card(at, id, |c| c.link = Some(Link::Slide(to)));
    }

    /// For a block none of whose cards has a slide yet.
    fn plain_section(&self, title: &str) -> Vec<SlideElement> {
        let new = |at, kind| SlideElement::new(Uuid::nil(), at, kind);
        let words = |text: &str, role| SlideKind::Text {
            text: text.into(),
            style: Default::default(),
            role,
        };
        let mut back = new(
            [3.75, 4.0, 9.0, 7.0],
            SlideKind::Button {
                label: "Back".into(),
            },
        );
        back.link = Some(Link::Back);
        let mut elements = vec![
            back,
            new([3.75, 19.5, 60.0, 11.0], words(title, TextRole::Title)),
            new([3.75, 38.0, 40.5, 40.0], words("", TextRole::Body)),
            new(
                [47.6, 15.0, 48.65, 80.0],
                SlideKind::Slider { media: Vec::new() },
            ),
        ];
        if self.theme.logo.is_some() {
            elements.push(new([82.25, 4.0, 14.0, 7.0], SlideKind::Logo));
        }
        elements
    }

    pub fn add_filter(&mut self, at: usize) {
        let color = self.theme.accent.clone();
        if let Some(block) = self.block_at(at) {
            block.filters.push(Filter {
                id: Uuid::new_v4(),
                label: "New filter".into(),
                color,
            });
        }
    }

    pub fn change_filter(&mut self, at: usize, id: FilterId, f: impl FnOnce(&mut Filter)) {
        if let Some(filter) = self
            .block_at(at)
            .and_then(|b| b.filters.iter_mut().find(|x| x.id == id))
        {
            f(filter);
        }
    }

    pub fn remove_filter(&mut self, at: usize, id: FilterId) {
        if let Some(block) = self.block_at(at) {
            block.filters.retain(|f| f.id != id);
            for card in &mut block.cards {
                card.filters.retain(|f| *f != id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{builtin_templates, InteractiveFrame, Theme};

    /// A built-in deck whose cards lead to slides, and the slide its block is on.
    fn linked() -> (Deck, usize) {
        let media = |_: &str| Some(Uuid::from_u128(7));
        builtin_templates(&Theme::default(), &media)
            .into_iter()
            .find_map(|t| {
                let content = serde_json::to_value(&t.content).ok()?;
                let f: InteractiveFrame = serde_json::from_value(content.clone()).ok()?;
                let (deck, _) = Deck::from_frame(&f, content, &|_| false).ok()?;
                let at = deck.slides.iter().position(|s| {
                    s.block()
                        .is_some_and(|b| !b.opens_in_place() && !b.cards.is_empty())
                })?;
                Some((deck, at))
            })
            .expect("a template with linked cards")
    }

    fn cards(deck: &Deck, at: usize) -> Vec<Card> {
        deck.slides[at].block().unwrap().cards.clone()
    }

    #[test]
    fn a_card_can_be_added_given_a_slide_copied_moved_and_removed() {
        let (mut deck, at) = linked();
        let (count, slides) = (cards(&deck, at).len(), deck.slides.len());

        let id = deck.add_card(at, count).unwrap();
        deck.add_card_slide(at, id);
        assert_eq!(deck.slides.len(), slides + 1);
        let Some(Link::Slide(to)) = cards(&deck, at)[count].link else {
            panic!("the new card leads nowhere");
        };
        deck.set_card_words(at, id, CardField::Title, "Launch".into());
        let made = deck.slides.iter().find(|s| s.id == to).unwrap();
        assert_eq!(made.name, "Launch");
        assert!(made.elements.iter().any(|e| e.link == Some(Link::Back)));

        let copy = deck.duplicate_card(at, id).unwrap();
        assert_eq!(deck.slides.len(), slides + 2);
        assert_ne!(cards(&deck, at)[count + 1].link, Some(Link::Slide(to)));

        let first = cards(&deck, at)[0].id;
        deck.move_card(at, copy, first);
        assert_eq!(cards(&deck, at)[0].id, copy);

        deck.remove_card(at, copy);
        assert_eq!(cards(&deck, at).len(), count + 1);
        // Its slide stays.
        assert_eq!(deck.slides.len(), slides + 2);
    }

    #[test]
    fn the_two_halves_of_a_folder_share_one_body() {
        let (mut deck, at) = linked();
        let id = cards(&deck, at)[0].id;
        deck.change_card(at, id, |c| c.open = Some(Box::default()));
        deck.set_card_words(at, id, CardField::Points, "One\nTwo".into());
        deck.set_card_words(at, id, CardField::More, "The story".into());
        let card = cards(&deck, at)[0].clone();
        assert_eq!(card.words(CardField::Points), "One\nTwo");
        assert_eq!(card.words(CardField::More), "The story");
    }

    #[test]
    fn a_removed_filter_leaves_the_cards() {
        let (mut deck, at) = linked();
        deck.add_filter(at);
        let filter = deck.slides[at].block().unwrap().filters.last().unwrap().id;
        let id = cards(&deck, at)[0].id;
        deck.change_card(at, id, |c| c.filters.push(filter));
        deck.remove_filter(at, filter);
        assert!(!cards(&deck, at)[0].filters.contains(&filter));
    }
}
