//! The bundled marker icons: simple outline drawings on a 24×24 grid, drawn in the current text
//! colour so they follow the theme.

use leptos::prelude::*;

/// SVG path data for an icon id from `frames_core::ICON_IDS`.
pub fn icon_path(id: &str) -> Option<&'static str> {
    Some(match id {
        "star" => "M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z",
        "flag" => "M5 21V4M5 4h11l-2 4 2 4H5",
        "heart" => "M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.5A4 4 0 0 1 19 10c0 5.6-7 10-7 10z",
        "bulb" => "M9 18h6M10 21h4M12 3a6 6 0 0 0-3.5 10.9c.6.5 1 1.2 1 2.1h5c0-.9.4-1.6 1-2.1A6 6 0 0 0 12 3z",
        "chart" => "M4 20V4M4 20h16M8 16v-4M12 16V8M16 16v-6",
        "rocket" => "M12 3c3 2 5 5 5 9l-2 3H9l-2-3c0-4 2-7 5-9zM9 15l-2 4 3-1M15 15l2 4-3-1M12 9.5v.01",
        "trophy" => "M8 4h8v5a4 4 0 0 1-8 0zM8 6H5a3 3 0 0 0 3 4M16 6h3a3 3 0 0 1-3 4M12 13v4M9 20h6M10 17h4",
        "target" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 12h.01",
        "key" => "M8 11a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM11 14l9-9M16 9l2 2M14 11l2 2",
        "gear" => "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1",
        "globe" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18",
        "pin" => "M12 21s-6-6-6-11a6 6 0 0 1 12 0c0 5-6 11-6 11zM12 8a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",
        "home" => "M4 11l8-7 8 7M6 10v10h12V10M10 20v-5h4v5",
        "building" => "M6 21V4h12v17M3 21h18M9 8h2M13 8h2M9 12h2M13 12h2M10 21v-4h4v4",
        "factory" => "M3 21V10l6 4V10l6 4V5h5v16zM7 18h2M12 18h2",
        "cart" => "M3 4h3l2 11h10l2-8H7M9 20v.01M17 20v.01",
        "tag" => "M3 12V4h8l10 10-8 8zM7.5 8v.01",
        "gift" => "M4 10h16v10H4zM3 7h18v3H3zM12 7v13M12 7c-2-4-6-3-4 0M12 7c2-4 6-3 4 0",
        "mail" => "M3 6h18v12H3zM3 7l9 7 9-7",
        "phone" => "M7 3h10v18H7zM11 18h2",
        "chat" => "M4 5h16v11H10l-4 4v-4H4z",
        "user" => "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 21c0-4 4-6 8-6s8 2 8 6",
        "people" => "M9 5a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM3 20c0-3 3-5 6-5s6 2 6 5M17 6a2.5 2.5 0 1 1 0 5M16 15c3 0 5 2 5 5",
        "handshake" => "M2 12l4-4 5 2 4-2 5 4-3 3-4 3-3 1-2-1-2-2zM6 8l-4 4M18 8l4 4",
        "book" => "M4 5a3 3 0 0 1 3-1h5v16H7a3 3 0 0 0-3 1zM20 5a3 3 0 0 0-3-1h-5v16h5a3 3 0 0 1 3 1z",
        "pencil" => "M4 20l1-5L16 4l4 4L9 19zM14 6l4 4",
        "camera" => "M3 8h4l2-3h6l2 3h4v12H3zM12 11a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z",
        "video" => "M3 6h12v12H3zM15 10l6-3v10l-6-3",
        "music" => "M9 18V5l10-2v13M9 18a3 3 0 1 1-3-3 3 3 0 0 1 3 3zM19 16a3 3 0 1 1-3-3 3 3 0 0 1 3 3z",
        "leaf" => "M5 19C5 9 11 4 20 4c0 9-5 15-15 15zM5 19l8-8",
        "sun" => "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2",
        "cloud" => "M7 18a4 4 0 0 1-.5-8A6 6 0 0 1 18 11a3.5 3.5 0 0 1-.5 7z",
        "bolt" => "M13 3L5 14h6l-1 7 8-11h-6z",
        "shield" => "M12 3l8 3v6c0 5-4 8-8 9-4-1-8-4-8-9V6z",
        "lock" => "M6 11h12v10H6zM8 11V8a4 4 0 0 1 8 0v3",
        "clock" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2",
        "calendar" => "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4",
        "coin" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM14.5 9H11a1.5 1.5 0 0 0 0 3h2a1.5 1.5 0 0 1 0 3H9.5M12 7v2M12 15v2",
        "truck" => "M2 6h12v10H2zM14 9h4l3 3v4h-7zM6 19v.01M17 19v.01",
        "puzzle" => "M5 8h4a2 2 0 1 1 4 0h4v4a2 2 0 1 1 0 4v4H5z",
        "search" => "M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM15.5 15.5L21 21",
        "cpu" => "M6 6h12v12H6zM10 10h4v4h-4zM9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3",
        "film" => "M3 5h18v14H3zM7 5v14M17 5v14M3 9.5h4M3 14.5h4M17 9.5h4M17 14.5h4",
        _ => return None,
    })
}

/// One bundled icon, in the current text colour.
#[component]
pub fn MarkerIcon(#[prop(into)] id: String) -> impl IntoView {
    let d = icon_path(&id)
        .unwrap_or("M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z");
    view! {
        <svg
            class="tlx-icon"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.9"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
        >
            <path d=d />
        </svg>
    }
}

/// An icon on an editor toolbar button.
pub(crate) fn tool_icon(name: &'static str) -> impl IntoView {
    let d = match name {
        "left" => "M19 12H5M11 6l-6 6 6 6",
        "right" => "M5 12h14M13 6l6 6-6 6",
        "duplicate" => "M9 9h11v11H9zM5 15H4V4h11v1",
        "more" => "M5 12h.01M12 12h.01M19 12h.01",
        "delete" => "M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3",
        "picture" => "M3 5h18v14H3zM3 16l5-5 4 4 3-3 6 6M15.5 9v.01",
        "marker" => "M12 21s-6-6-6-11a6 6 0 0 1 12 0c0 5-6 11-6 11zM12 8a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",
        "attach" => "M20 11l-8.5 8.5a5 5 0 0 1-7-7L13 4a3.3 3.3 0 0 1 4.7 4.7L9.5 17a1.7 1.7 0 0 1-2.4-2.4L15 7",
        _ => "",
    };
    view! {
        <svg class="tool-icon" viewBox="0 0 24 24" aria-hidden="true">
            <path d=d />
        </svg>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_icon_has_a_drawing() {
        for id in frames_core::ICON_IDS {
            assert!(icon_path(id).is_some(), "{id}");
        }
    }
}
