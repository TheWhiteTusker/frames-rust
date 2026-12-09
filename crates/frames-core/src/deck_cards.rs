//! Editing the cards of a timeline or showcase on a deck: their words, adding, copying, moving and
//! removing them, the slides they lead to, and the block's filters.

use crate::{
    join_body, split_body, BlockView, Card, Deck, Detail, Filter, FilterId, Link, ShowKind,
    ShowcaseStyle, Slide, SlideElement, SlideKind, SmartBlock, TextRole,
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
    // A case study.
    Client,
    Location,
    Challenge,
    Approach,
    Solution,
    ResultValue(u8),
    ResultLabel(u8),
    Quote,
    QuoteBy,
    // A person who said something, or a guest.
    Designation,
    Company,
    Words,
    // The block's own words, where it draws them (case studies, feedback, guests).
    Heading,
    Headline,
    Line,
    QrTitle,
    QrLine,
}

impl CardField {
    /// From the name the views mark their words with.
    pub fn named(name: &str) -> Option<Self> {
        let numbered = |prefix: &str| {
            name.strip_prefix(prefix)?
                .strip_suffix(')')?
                .parse::<u8>()
                .ok()
        };
        if let Some(n) = numbered("ResultValue(") {
            return Some(Self::ResultValue(n));
        }
        if let Some(n) = numbered("ResultLabel(") {
            return Some(Self::ResultLabel(n));
        }
        Some(match name {
            "Client" => Self::Client,
            "Location" => Self::Location,
            "Challenge" => Self::Challenge,
            "Approach" => Self::Approach,
            "Solution" => Self::Solution,
            "Quote" => Self::Quote,
            "QuoteBy" => Self::QuoteBy,
            "Designation" => Self::Designation,
            "Company" => Self::Company,
            "Words" => Self::Words,
            "Heading" => Self::Heading,
            "Headline" => Self::Headline,
            "Line" => Self::Line,
            "QrTitle" => Self::QrTitle,
            "QrLine" => Self::QrLine,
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
            Self::Client => crate::CLIENT_MAX,
            Self::Location => crate::LOCATION_MAX,
            Self::Challenge | Self::Approach | Self::Solution => crate::CASE_BLOCK_MAX,
            Self::ResultValue(_) => crate::RESULT_VALUE_MAX,
            Self::ResultLabel(_) => crate::RESULT_LABEL_MAX,
            Self::Quote => crate::QUOTE_MAX,
            Self::QuoteBy => crate::QUOTE_BY_MAX,
            Self::Designation | Self::Company => crate::PERSON_MAX,
            Self::Words => crate::FEEDBACK_MAX,
            Self::Heading => 60,
            Self::Headline => crate::HEADLINE_MAX,
            Self::Line => crate::WELCOME_LINE_MAX,
            Self::QrTitle | Self::QrLine => crate::QR_WORDS_MAX,
        }
    }

    pub fn multiline(self) -> bool {
        matches!(
            self,
            Self::Body
                | Self::Points
                | Self::More
                | Self::Challenge
                | Self::Approach
                | Self::Solution
                | Self::Quote
                | Self::Words
        )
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
            CardField::Client => of_open(|d| &d.case.client),
            CardField::Location => of_open(|d| &d.case.location),
            CardField::Challenge => of_open(|d| &d.case.challenge),
            CardField::Approach => of_open(|d| &d.case.approach),
            CardField::Solution => of_open(|d| &d.case.solution),
            CardField::Quote => of_open(|d| &d.case.quote),
            CardField::QuoteBy => of_open(|d| &d.case.quote_by),
            CardField::ResultValue(n) | CardField::ResultLabel(n) => open
                .and_then(|d| d.case.results.get(usize::from(n)))
                .map(|r| match field {
                    CardField::ResultValue(_) => r.value.clone(),
                    _ => r.label.clone(),
                })
                .unwrap_or_default(),
            CardField::Designation => of_open(|d| &d.said.designation),
            CardField::Company => of_open(|d| &d.said.company),
            CardField::Words => of_open(|d| &d.said.words),
            // Not a card's.
            CardField::Heading
            | CardField::Headline
            | CardField::Line
            | CardField::QrTitle
            | CardField::QrLine => String::new(),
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
                    CardField::More => open.body = join_body(&points, &words),
                    CardField::Client => open.case.client = words,
                    CardField::Location => open.case.location = words,
                    CardField::Challenge => open.case.challenge = words,
                    CardField::Approach => open.case.approach = words,
                    CardField::Solution => open.case.solution = words,
                    CardField::Quote => open.case.quote = words,
                    CardField::QuoteBy => open.case.quote_by = words,
                    CardField::ResultValue(n) | CardField::ResultLabel(n) => {
                        let (results, at) = (&mut open.case.results, usize::from(n));
                        if results.len() <= at {
                            results.resize_with(at + 1, Default::default);
                        }
                        if field == CardField::ResultValue(n) {
                            results[at].value = words;
                        } else {
                            results[at].label = words;
                        }
                        while results.last().is_some_and(|r| *r == Default::default()) {
                            results.pop();
                        }
                    }
                    CardField::Designation => open.said.designation = words,
                    CardField::Company => open.said.company = words,
                    CardField::Words => open.said.words = words,
                    _ => {}
                }
            }
        }
    }
}

impl SmartBlock {
    /// The cards of these hold their own content; the others' lead to slides.
    pub fn opens_in_place(&self) -> bool {
        self.can_open() || self.kind != ShowKind::Products
    }

    /// A card can be shown open where it is: Strips, Folders and the case study wheel.
    pub fn can_open(&self) -> bool {
        match self.kind {
            ShowKind::Products => matches!(
                self.view,
                crate::BlockView::Showcase {
                    style: ShowcaseStyle::Strips | ShowcaseStyle::Folders
                }
            ),
            kind => kind == ShowKind::CaseStudies,
        }
    }

    /// A card's words, or with the nil id the block's own. `brand` is for the guest headline.
    pub fn words(&self, id: Uuid, field: CardField, brand: &str) -> Option<String> {
        if !id.is_nil() {
            return self.card(id).map(|c| c.words(field));
        }
        let wall = self.wall.as_deref();
        let welcome = self.welcome.as_deref();
        Some(match field {
            CardField::Heading => self.heading.clone(),
            CardField::Subtitle => self.subtitle.clone(),
            CardField::Headline => welcome?.headline_for(brand),
            CardField::Line => welcome?.line_shown().to_string(),
            CardField::QrTitle => wall?.qr_title.clone(),
            CardField::QrLine => wall?.qr_line.clone(),
            _ => return None,
        })
    }

    fn set_own_words(&mut self, field: CardField, words: String) {
        match field {
            CardField::Heading => self.heading = words,
            CardField::Subtitle => self.subtitle = words,
            CardField::Headline | CardField::Line => {
                if let Some(w) = &mut self.welcome {
                    if field == CardField::Headline {
                        w.headline = Some(words);
                    } else {
                        w.line = Some(words);
                    }
                }
            }
            CardField::QrTitle | CardField::QrLine => {
                if let Some(w) = &mut self.wall {
                    if field == CardField::QrTitle {
                        w.qr_title = words;
                    } else {
                        w.qr_line = words;
                    }
                }
            }
            _ => {}
        }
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

/// A section on a slide: the slide it leads to, and the items on this slide that lead there.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// What the section is called (a card's section slide's name).
    pub name: String,
    /// The slide it leads to, if it leads anywhere.
    pub slide: Option<Uuid>,
    pub items: Vec<Uuid>,
    /// Set for a smart block's card: the card's box is outlined instead of items.
    pub card: Option<Uuid>,
}

/// Sections under one heading: a smart block's name, or "Other sections".
#[derive(Clone, Debug, PartialEq)]
pub struct SectionGroup {
    pub name: String,
    pub sections: Vec<Section>,
}

pub const OTHER_SECTIONS: &str = "Other sections";

const NEW_TITLE: &str = "New section";

fn new_title(kind: ShowKind) -> &'static str {
    match kind {
        ShowKind::Products => NEW_TITLE,
        ShowKind::CaseStudies => "New case study",
        ShowKind::Feedback => "Name",
        ShowKind::Welcome => "Guest name",
    }
}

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
        let title = new_title(block.kind);
        let open = block.opens_in_place().then(|| {
            Box::new(Detail {
                title: title.into(),
                ..Detail::default()
            })
        });
        let card = Card {
            id,
            label,
            title: title.into(),
            text: String::new(),
            cover: None,
            rotate: 0,
            radius: 0,
            transparency: 0,
            focus: Default::default(),
            marker: Default::default(),
            colour: Some(count as u32),
            filters: Vec::new(),
            styles: Default::default(),
            runs: Default::default(),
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
        if id.is_nil() {
            if let Some(block) = self.block_at(at) {
                block.set_own_words(field, words);
            }
            return;
        }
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
        let elements = self.section_elements(sections.first().copied(), &title, &card.label);
        let slide = Slide {
            transition: Default::default(),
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

    /// The elements of a new section: its way back, logo and headings like `like`'s (a plain layout
    /// without one); the words and pictures are left for the new section's own.
    fn section_elements(&self, like: Option<usize>, title: &str, label: &str) -> Vec<SlideElement> {
        let title = title.to_string();
        let card = label;
        let mut elements: Vec<SlideElement> = match like {
            // Its way back, logo and headings; the words and pictures are this card's own.
            Some(like) => self.slides[like]
                .elements
                .iter()
                .filter_map(|e| {
                    let mut e = e.clone();
                    // Its way back (a shape and words, grouped) is kept as it is.
                    if e.link == Some(Link::Back) {
                        return Some(e);
                    }
                    match &mut e.kind {
                        SlideKind::Logo => {}
                        SlideKind::Button { .. } => {}
                        SlideKind::Slider { media } => media.clear(),
                        SlideKind::Text { text, role, .. } => match role {
                            TextRole::Title => *text = title.clone(),
                            TextRole::Label => *text = card.to_string(),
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
        // New ids; what was grouped stays grouped, in groups of its own.
        let mut groups: Vec<(Uuid, Uuid)> = Vec::new();
        for e in &mut elements {
            e.id = Uuid::new_v4();
            e.group = e.group.map(|old| {
                if let Some((_, new)) = groups.iter().find(|g| g.0 == old) {
                    *new
                } else {
                    let new = Uuid::new_v4();
                    groups.push((old, new));
                    new
                }
            });
        }
        elements
    }

    /// The title "Make this a section" offers: the first words in the selection.
    pub fn section_title_guess(&self, at: usize, ids: &[Uuid]) -> String {
        self.slides
            .get(at)
            .into_iter()
            .flat_map(|s| s.elements.iter())
            .filter(|e| ids.contains(&e.id))
            .find_map(|e| match &e.kind {
                SlideKind::Text { text, .. } if !text.trim().is_empty() => {
                    Some(text.trim().to_string())
                }
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Makes the picked items a named section: one group (one item is fine) with a name. It
    /// leads nowhere; linking is separate. An empty name, a smart block or something that is
    /// already a section makes nothing.
    pub fn make_section_titled(&mut self, at: usize, ids: &[Uuid], title: &str) -> bool {
        let name = title.trim();
        let Some(slide) = self.slides.get_mut(at).filter(|_| !name.is_empty()) else {
            return false;
        };
        let picked: Vec<&SlideElement> = slide
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id))
            .collect();
        if picked.is_empty() || picked.iter().any(|e| !e.can_link() || e.section.is_some()) {
            return false;
        }
        let group = match picked[0].group {
            Some(g) if picked.iter().all(|e| e.group == Some(g)) => g,
            _ => Uuid::new_v4(),
        };
        for e in &mut slide.elements {
            if ids.contains(&e.id) {
                e.group = Some(group);
                e.section = Some(name.to_string());
            }
        }
        true
    }

    /// The ids of the section the picked items belong to (all its items), if any.
    pub fn section_items(&self, at: usize, ids: &[Uuid]) -> Vec<Uuid> {
        let Some(slide) = self.slides.get(at) else {
            return Vec::new();
        };
        let groups: Vec<Uuid> = slide
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id) && e.section.is_some())
            .filter_map(|e| e.group)
            .collect();
        slide
            .elements
            .iter()
            .filter(|e| e.section.is_some() && e.group.is_some_and(|g| groups.contains(&g)))
            .map(|e| e.id)
            .collect()
    }

    /// The name of the section the picked items are (all of it), if they are one.
    pub fn section_name(&self, at: usize, ids: &[Uuid]) -> Option<String> {
        self.slides
            .get(at)?
            .elements
            .iter()
            .find(|e| ids.contains(&e.id))
            .and_then(|e| e.section.clone())
    }

    /// Renames a section (not the slide it leads to). An empty name changes nothing.
    pub fn rename_section(&mut self, at: usize, ids: &[Uuid], name: &str) -> bool {
        let name = name.trim();
        let items = self.section_items(at, ids);
        match self.slides.get_mut(at) {
            Some(slide) if !name.is_empty() && !items.is_empty() => {
                for e in &mut slide.elements {
                    if items.contains(&e.id) {
                        e.section = Some(name.to_string());
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// Takes a section apart: its items are separate again, it has no name and no link.
    pub fn ungroup_section(&mut self, at: usize, ids: &[Uuid]) -> bool {
        let items = self.section_items(at, ids);
        let Some(slide) = self.slides.get_mut(at).filter(|_| !items.is_empty()) else {
            return false;
        };
        for e in &mut slide.elements {
            if items.contains(&e.id) {
                e.section = None;
                e.group = None;
                e.link = None;
            }
        }
        true
    }

    /// Link, "New slide": a slide laid out like the other sections, named for the section (or
    /// "New slide") and placed after the last section slide, and the picked items lead to it.
    /// Returns the new slide's place.
    pub fn link_new_slide(&mut self, at: usize, ids: &[Uuid]) -> Option<usize> {
        let slide = self.slides.get(at)?;
        let picked: Vec<&SlideElement> = slide
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id))
            .collect();
        if picked.is_empty() || picked.iter().any(|e| !e.can_link()) {
            return None;
        }
        let title = picked
            .iter()
            .find_map(|e| e.section.clone())
            .unwrap_or_else(|| "New slide".to_string());
        let here = slide.id;
        let linked = |l: Option<Link>| match l {
            Some(Link::Slide(to)) if to != here => self.slides.iter().position(|s| s.id == to),
            _ => None,
        };
        let sections: Vec<usize> = self
            .slides
            .iter()
            .flat_map(|s| {
                s.elements
                    .iter()
                    .flat_map(|e| {
                        let cards = match &e.kind {
                            SlideKind::Block(b) => b.cards.iter().map(|c| c.link).collect(),
                            _ => Vec::new(),
                        };
                        cards.into_iter().chain([e.link])
                    })
                    .collect::<Vec<_>>()
            })
            .filter_map(linked)
            .collect();
        let elements = self.section_elements(sections.first().copied(), &title, "");
        let new = Slide {
            transition: Default::default(),
            id: Uuid::new_v4(),
            name: title,
            welcome_loop: false,
            background: None,
            elements,
        };
        let to = new.id;
        let after = sections.into_iter().max().unwrap_or(at).max(at);
        let ids: Vec<Uuid> = picked.iter().map(|e| e.id).collect();
        self.slides.insert(after + 1, new);
        for e in &mut self.slides[at].elements {
            if ids.contains(&e.id) {
                e.link = Some(Link::Slide(to));
            }
        }
        Some(after + 1)
    }

    /// The sections on a slide: each named group, with its items and where it leads (if
    /// anywhere), in reading order (top to bottom, then left to right). Linked groups that are
    /// not named are not sections.
    pub fn sections_on(&self, at: usize) -> Vec<Section> {
        let Some(slide) = self.slides.get(at) else {
            return Vec::new();
        };
        let mut found: Vec<(Section, Option<Uuid>, (f32, f32))> = Vec::new();
        for e in &slide.elements {
            let (Some(name), Some(group)) = (&e.section, e.group) else {
                continue;
            };
            match found.iter_mut().find(|f| f.1 == Some(group)) {
                Some((section, _, corner)) => {
                    section.items.push(e.id);
                    *corner = (corner.0.min(e.y), corner.1.min(e.x));
                }
                None => {
                    let to = match e.link {
                        Some(Link::Slide(to)) if self.slides.iter().any(|s| s.id == to) => Some(to),
                        _ => None,
                    };
                    found.push((
                        Section {
                            name: name.clone(),
                            slide: to,
                            items: vec![e.id],
                            card: None,
                        },
                        Some(group),
                        (e.y, e.x),
                    ));
                }
            }
        }
        found.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
        found.into_iter().map(|f| f.0).collect()
    }

    /// The sections on a slide, grouped: one group per smart block (named for it, its cards in
    /// card order, only cards with a linked slide), then "Other sections". Empty groups are left out.
    pub fn section_groups(&self, at: usize) -> Vec<SectionGroup> {
        let Some(slide) = self.slides.get(at) else {
            return Vec::new();
        };
        let mut groups: Vec<SectionGroup> = Vec::new();
        for e in &slide.elements {
            let SlideKind::Block(block) = &e.kind else {
                continue;
            };
            let sections: Vec<Section> = block
                .cards
                .iter()
                .filter_map(|c| match c.link {
                    Some(Link::Slide(to)) if self.slides.iter().any(|s| s.id == to) => {
                        Some(Section {
                            name: self
                                .slides
                                .iter()
                                .find(|x| x.id == to)
                                .map(|x| x.name.clone())
                                .unwrap_or_default(),
                            slide: Some(to),
                            items: Vec::new(),
                            card: Some(c.id),
                        })
                    }
                    _ => None,
                })
                .collect();
            if sections.is_empty() {
                continue;
            }
            let name = match (&block.view, block.kind) {
                (BlockView::Timeline { .. }, _) => "Timeline",
                (_, ShowKind::Products) => "Showcase",
                (_, ShowKind::CaseStudies) => "Case studies",
                (_, ShowKind::Welcome) => "Guests",
                (_, ShowKind::Feedback) => "Feedback",
            };
            let same = groups.iter().filter(|g| g.name.starts_with(name)).count();
            groups.push(SectionGroup {
                name: if same == 0 {
                    name.to_string()
                } else {
                    format!("{name} {}", same + 1)
                },
                sections,
            });
        }
        let other = self.sections_on(at);
        if !other.is_empty() {
            groups.push(SectionGroup {
                name: OTHER_SECTIONS.to_string(),
                sections: other,
            });
        }
        groups
    }

    /// Renames a slide (a section's title is its slide's name). An empty name changes nothing.
    pub fn rename_slide(&mut self, id: Uuid, name: &str) -> bool {
        let name = name.trim();
        match self.slides.iter_mut().find(|s| s.id == id) {
            Some(s) if !name.is_empty() => {
                s.name = name.to_string();
                true
            }
            _ => false,
        }
    }

    /// For a block none of whose cards has a slide yet.
    fn plain_section(&self, title: &str) -> Vec<SlideElement> {
        let new = |at, kind| SlideElement::new(Uuid::nil(), at, kind);
        let words = |text: &str, role| SlideKind::Text {
            text: text.into(),
            style: Default::default(),
            role,
            rich: Vec::new(),
            fixed: false,
        };
        let mut back = new(
            [3.75, 4.0, 9.0, 7.0],
            SlideKind::Button {
                label: "Back".into(),
                look: Default::default(),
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
        elements.iter_mut().for_each(crate::deck::settle);
        // Its way back is a shape and words, not a button.
        let mut made = Vec::new();
        for e in elements {
            match &e.kind {
                SlideKind::Button { label, look } => made.extend(crate::button_elements(
                    &e,
                    label,
                    look,
                    &self.theme,
                    &self.theme.background,
                    (self.width, self.height),
                )),
                _ => made.push(e),
            }
        }
        made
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

    fn words(text: &str) -> SlideKind {
        SlideKind::Text {
            text: text.into(),
            style: Default::default(),
            role: TextRole::Plain,
            rich: Vec::new(),
            fixed: false,
        }
    }

    fn shape(x: f32, y: f32) -> SlideElement {
        SlideElement::new(
            Uuid::new_v4(),
            [x, y, 5.0, 5.0],
            SlideKind::Shape {
                shape: crate::LayerShape::Rect,
                ink: crate::Ink::Auto,
            },
        )
    }

    fn element<'a>(deck: &'a Deck, at: usize, id: Uuid) -> &'a SlideElement {
        deck.slides[at]
            .elements
            .iter()
            .find(|e| e.id == id)
            .unwrap()
    }

    #[test]
    fn make_this_a_section_names_a_group_without_linking_or_adding_a_slide() {
        let (mut deck, at) = linked();
        let a = SlideElement::new(Uuid::new_v4(), [5.0, 5.0, 10.0, 5.0], words("Home"));
        let b = SlideElement::new(Uuid::new_v4(), [5.0, 5.0, 10.0, 5.0], SlideKind::Logo);
        let ids = [a.id, b.id];
        deck.slides[at].elements.extend([a, b]);
        let slides = deck.slides.len();
        assert_eq!(deck.section_title_guess(at, &ids), "Home");
        assert!(!deck.make_section_titled(at, &ids, "  "));
        assert!(deck.make_section_titled(at, &ids, " Home page "));
        assert_eq!(deck.slides.len(), slides);
        let (x, y) = (element(&deck, at, ids[0]), element(&deck, at, ids[1]));
        assert!(x.link.is_none() && y.link.is_none());
        assert!(x.group.is_some() && x.group == y.group);
        assert_eq!(x.section.as_deref(), Some("Home page"));
        // Already a section: nothing more to make.
        assert!(!deck.make_section_titled(at, &ids, "Again"));
        // One item is fine.
        let one = shape(50.0, 50.0);
        let oid = one.id;
        deck.slides[at].elements.push(one);
        assert!(deck.make_section_titled(at, &[oid], "Solo"));
        assert_eq!(deck.section_name(at, &[oid]).as_deref(), Some("Solo"));
        // Listed by name, leading nowhere; renaming changes only the name.
        let listed = deck.sections_on(at);
        let home = listed.iter().find(|s| s.name == "Home page").unwrap();
        assert_eq!(home.slide, None);
        assert!(deck.rename_section(at, &ids, " Start "));
        assert_eq!(deck.section_name(at, &ids).as_deref(), Some("Start"));
        assert!(!deck.rename_section(at, &ids, " "));
        assert_eq!(deck.slides.len(), slides);
    }

    #[test]
    fn link_new_slide_creates_and_links_one_slide_named_for_the_section() {
        let (mut deck, at) = linked();
        let (a, b) = (shape(5.0, 5.0), shape(20.0, 5.0));
        let ids = [a.id, b.id];
        deck.slides[at].elements.extend([a, b]);
        deck.make_section_titled(at, &ids, "Pricing");
        let slides = deck.slides.len();
        let new = deck.link_new_slide(at, &ids).unwrap();
        assert_eq!(deck.slides.len(), slides + 1);
        assert_eq!(deck.slides[new].name, "Pricing");
        let to = deck.slides[new].id;
        assert!(ids
            .iter()
            .all(|i| element(&deck, at, *i).link == Some(Link::Slide(to))));
        // The section now leads there; renaming the section leaves the slide's name alone.
        let listed = deck.sections_on(at);
        assert_eq!(listed[0].slide, Some(to));
        deck.rename_section(at, &ids, "Costs");
        assert_eq!(deck.slides[new].name, "Pricing");
        // Not a section: "New slide".
        let plain = shape(40.0, 40.0);
        let pid = plain.id;
        deck.slides[at].elements.push(plain);
        let other = deck.link_new_slide(at, &[pid]).unwrap();
        assert_eq!(deck.slides[other].name, "New slide");
    }

    #[test]
    fn ungroup_section_removes_its_name_group_and_link() {
        let (mut deck, at) = linked();
        let (a, b) = (shape(5.0, 5.0), shape(20.0, 5.0));
        let ids = [a.id, b.id];
        deck.slides[at].elements.extend([a, b]);
        deck.make_section_titled(at, &ids, "Pricing");
        deck.link_new_slide(at, &ids);
        let before = deck.clone();
        // Picking one item takes the whole section apart.
        assert!(deck.ungroup_section(at, &ids[..1]));
        for i in ids {
            let e = element(&deck, at, i);
            assert!(e.section.is_none() && e.group.is_none() && e.link.is_none());
        }
        assert!(deck.sections_on(at).is_empty());
        // Undo is the editor putting the earlier deck back: it was all one change.
        let back = serde_json::to_string(&before).unwrap();
        assert!(back.contains("Pricing"));
        // A plain group taken apart also loses a name it had.
        let mut again = before;
        again.slides[at].group(&ids, false);
        assert!(again.sections_on(at).is_empty());
    }

    #[test]
    fn a_linked_button_group_is_not_listed_as_a_section() {
        let (mut deck, at) = linked();
        let (a, b) = (shape(5.0, 5.0), shape(20.0, 5.0));
        let ids = [a.id, b.id];
        deck.slides[at].elements.extend([a, b]);
        deck.slides[at].group(&ids, true);
        let to = deck.slides[(at + 1) % deck.slides.len()].id;
        deck.slides[at].set_link(&ids, Some(Link::Slide(to)));
        assert!(deck.sections_on(at).is_empty());
        assert!(deck
            .section_groups(at)
            .iter()
            .all(|g| g.name != OTHER_SECTIONS));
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
    fn case_studies_feedback_and_guests_convert_and_take_words() {
        let media = |_: &str| Some(Uuid::from_u128(7));
        let mut kinds = Vec::new();
        for t in builtin_templates(&Theme::default(), &media) {
            let content = serde_json::to_value(&t.content).unwrap();
            let Ok(f) = serde_json::from_value::<InteractiveFrame>(content.clone()) else {
                continue;
            };
            let Ok((mut deck, _)) = Deck::from_frame(&f, content, &|_| false) else {
                continue;
            };
            let Some(at) = deck
                .slides
                .iter()
                .position(|s| s.block().is_some_and(|b| b.kind != ShowKind::Products))
            else {
                continue;
            };
            let block = deck.slides[at].block().unwrap().clone();
            kinds.push(block.kind);
            assert!(block
                .cards
                .iter()
                .all(|c| c.open.is_some() && c.link.is_none()));
            let id = deck.add_card(at, 0).unwrap();
            deck.set_card_words(at, id, CardField::ResultLabel(1), "Faster".into());
            deck.set_card_words(at, id, CardField::Company, "Acme".into());
            deck.set_card_words(at, Uuid::nil(), CardField::Heading, "Ours".into());
            let block = deck.slides[at].block().unwrap();
            let read = |field| block.words(id, field, "").unwrap();
            assert_eq!(read(CardField::ResultLabel(1)), "Faster");
            assert_eq!(read(CardField::Company), "Acme");
            assert_eq!(block.heading, "Ours");
        }
        for kind in [ShowKind::CaseStudies, ShowKind::Feedback, ShowKind::Welcome] {
            assert!(kinds.contains(&kind), "{kind:?}");
        }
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

    #[test]
    fn a_duplicated_slide_copies_every_card_and_keeps_their_links() {
        let (mut deck, at) = linked();
        let before = deck.slides.len();
        let old: Vec<(String, String, Option<Link>)> = cards(&deck, at)
            .iter()
            .map(|c| (c.title.clone(), c.text.clone(), c.link))
            .collect();
        let made = deck.duplicate_slide(at);
        assert_eq!(made, at + 1);
        assert_eq!(deck.slides.len(), before + 1);
        let copy: Vec<(String, String, Option<Link>)> = cards(&deck, made)
            .iter()
            .map(|c| (c.title.clone(), c.text.clone(), c.link))
            .collect();
        assert!(!old.is_empty());
        assert_eq!(old, copy);
        assert!(old.iter().any(|c| matches!(c.2, Some(Link::Slide(_)))));
    }

    #[test]
    fn a_blocks_linked_cards_are_listed_in_card_order_and_a_new_card_adds_a_row() {
        let (mut deck, at) = linked();
        let ids: Vec<Uuid> = deck.slides[at]
            .block()
            .unwrap()
            .cards
            .iter()
            .filter(|c| matches!(c.link, Some(Link::Slide(_))))
            .map(|c| c.id)
            .collect();
        assert!(!ids.is_empty());
        let groups = deck.section_groups(at);
        assert!(groups[0].name == "Timeline" || groups[0].name == "Showcase");
        let listed: Vec<Uuid> = groups[0].sections.iter().filter_map(|s| s.card).collect();
        assert_eq!(listed, ids);
        assert!(groups.iter().all(|g| !g.sections.is_empty()));
        let index = deck.slides[at].block().unwrap().cards.len();
        let new = deck.add_card(at, index).unwrap();
        assert_eq!(deck.section_groups(at)[0].sections.len(), ids.len());
        deck.add_card_slide(at, new);
        let after = &deck.section_groups(at)[0];
        assert_eq!(after.sections.len(), ids.len() + 1);
        assert_eq!(after.sections.last().unwrap().card, Some(new));
    }
}
