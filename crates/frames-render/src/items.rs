use frames_core::{
    Detail, Filter, FilterId, ItemId, MainView, Marker, MediaId, PictureFocus, TimelineLayout,
};

/// A timeline event or showcase item, reduced to what the views need.
#[derive(Clone)]
pub struct Item {
    pub id: ItemId,
    /// Date label on a timeline; empty on a showcase.
    pub tag: String,
    pub cover: Option<MediaId>,
    pub filter: Option<FilterId>,
    /// Showcase only: the filters it is in besides `filter`, and what a filled picture keeps.
    pub more_filters: Vec<FilterId>,
    pub focus: PictureFocus,
    /// The turn of a card picture that is not among the detail pictures.
    pub turn: u16,
    /// Its rounded edges (pixels at 1080 high) and how see-through it is (percent).
    pub radius: u16,
    pub transparency: u8,
    pub detail: Detail,
    /// Timeline only: what the marker shows and the short text under the title.
    pub marker: Marker,
    pub text: String,
    /// Which item colour this item has (see `Theme::sequence`).
    pub colour: u32,
}

impl Item {
    /// Whether a filter shows it; no filter shows everything.
    pub(crate) fn is_in(&self, wanted: Option<FilterId>) -> bool {
        wanted.is_none_or(|w| self.filter == Some(w) || self.more_filters.contains(&w))
    }

    /// How far the card's picture is turned.
    pub(crate) fn cover_turn(&self) -> u16 {
        self.detail
            .media
            .iter()
            .find(|m| Some(m.id) == self.cover)
            .map_or(self.turn, |m| m.rotate)
    }

    /// The rounding of the card's picture as a CSS length; empty when square.
    pub(crate) fn cover_corner(&self) -> String {
        if self.radius == 0 {
            String::new()
        } else {
            format!("calc(var(--fu, 1px) * {})", self.radius)
        }
    }

    /// How solid the card's picture is, 0 to 1.
    pub(crate) fn cover_opacity(&self) -> f64 {
        1.0 - f64::from(self.transparency.min(100)) / 100.0
    }
}

/// The timeline style of a main view (Cards for a showcase).
pub fn layout_of(main: &MainView) -> TimelineLayout {
    match main {
        MainView::Timeline { layout, .. } => *layout,
        MainView::Showcase { .. } => TimelineLayout::Cards,
    }
}

pub fn items_of(main: &MainView) -> (bool, Vec<Filter>, Vec<Item>) {
    match main {
        MainView::Timeline {
            filters, events, ..
        } => {
            // In the order they were arranged, not sorted by year.
            let items = events
                .iter()
                .enumerate()
                .map(|(ix, e)| Item {
                    colour: e.colour.unwrap_or(ix as u32),
                    id: e.id,
                    tag: e.label(),
                    cover: e.detail.media.first().map(|m| m.id),
                    filter: e.filter,
                    more_filters: Vec::new(),
                    focus: PictureFocus::default(),
                    turn: 0,
                    radius: 0,
                    transparency: 0,
                    detail: e.detail.clone(),
                    marker: e.marker.clone(),
                    text: e.text.clone(),
                })
                .collect();
            (true, filters.clone(), items)
        }
        MainView::Showcase { filters, items } => {
            let items = items
                .iter()
                .map(|i| Item {
                    id: i.id,
                    tag: String::new(),
                    cover: i.cover.or_else(|| i.detail.media.first().map(|m| m.id)),
                    filter: i.filter,
                    more_filters: i.more_filters.clone(),
                    focus: i.picture_focus,
                    turn: i.cover_rotate,
                    radius: 0,
                    transparency: 0,
                    detail: i.detail.clone(),
                    marker: Marker::default(),
                    text: i.text.clone(),
                    colour: 0,
                })
                .collect();
            (false, filters.clone(), items)
        }
    }
}
