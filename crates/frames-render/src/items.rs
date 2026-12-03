use frames_core::{Detail, Filter, FilterId, ItemId, MainView, Marker, MediaId, TimelineLayout};

/// A timeline event or showcase item, reduced to what the views need.
#[derive(Clone)]
pub struct Item {
    pub id: ItemId,
    /// Date label on a timeline; empty on a showcase.
    pub tag: String,
    pub cover: Option<MediaId>,
    pub filter: Option<FilterId>,
    pub detail: Detail,
    /// Timeline only: what the marker shows and the short text under the title.
    pub marker: Marker,
    pub text: String,
    /// Which item colour this item has (see `Theme::sequence`).
    pub colour: u32,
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
                    tag: if e.date_label.is_empty() {
                        e.year.to_string()
                    } else {
                        e.date_label.clone()
                    },
                    cover: e.detail.media.first().map(|m| m.id),
                    filter: e.filter,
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
                    detail: i.detail.clone(),
                    marker: Marker::default(),
                    text: String::new(),
                    colour: 0,
                })
                .collect();
            (false, filters.clone(), items)
        }
    }
}
