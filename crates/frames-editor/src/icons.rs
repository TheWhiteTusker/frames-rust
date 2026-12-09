use leptos::prelude::*;

/// Line icons drawn in the current text colour.
#[component]
pub fn Icon(name: &'static str) -> impl IntoView {
    let shapes = match name {
        "frames" => view! {
            <rect x="3" y="3" width="7.5" height="7.5" rx="1.8" />
            <rect x="13.5" y="3" width="7.5" height="7.5" rx="1.8" />
            <rect x="3" y="13.5" width="7.5" height="7.5" rx="1.8" />
            <rect x="13.5" y="13.5" width="7.5" height="7.5" rx="1.8" />
        }
        .into_any(),
        "brands" => view! {
            <path d="M12 3a9 9 0 1 0 0 18c1.1 0 2-.9 2-2 0-.5-.2-1-.5-1.3-.3-.4-.5-.8-.5-1.3 0-1.1.9-2 2-2h2.3A3.7 3.7 0 0 0 21 11c0-4.4-4-8-9-8z" />
            <circle cx="7.5" cy="11" r="1" />
            <circle cx="10.5" cy="7" r="1" />
            <circle cx="15.5" cy="7.5" r="1" />
        }
        .into_any(),
        "media" => view! {
            <rect x="3" y="4" width="18" height="16" rx="2" />
            <path d="M8 4v16M16 4v16M3 9h5M3 15h5M16 9h5M16 15h5" />
        }
        .into_any(),
        "panel" => view! {
            <rect x="3" y="4" width="18" height="16" rx="2" />
            <path d="M9 4v16" />
        }
        .into_any(),
        "back" => view! { <path d="M19 12H5M11 6l-6 6 6 6" /> }.into_any(),
        "undo" => view! { <path d="M9 7 4 12l5 5M4 12h10a6 6 0 0 1 6 6" /> }.into_any(),
        "redo" => view! { <path d="m15 7 5 5-5 5M20 12H10a6 6 0 0 0-6 6" /> }.into_any(),
        "saved" => view! { <path d="m5 12.5 4.5 4.5L19 7.5" /> }.into_any(),
        "saving" => view! { <path d="M12 4a8 8 0 1 0 8 8" /> }.into_any(),
        "warning" => view! { <path d="M12 4 3 20h18zM12 10v4M12 17v.01" /> }.into_any(),
        "items" => view! { <path d="M8 6h12M8 12h12M8 18h12M4 6v.01M4 12v.01M4 18v.01" /> }.into_any(),
        "styles" => view! { <path d="M3 12c3-6 6-6 9 0s6 6 9 0M6 8v.01M18 16v.01" /> }.into_any(),
        "settings" => view! {
            <path d="M4 7h10M18 7h2M4 17h2M10 17h10" />
            <circle cx="16" cy="7" r="2" />
            <circle cx="8" cy="17" r="2" />
        }
        .into_any(),
        "drag" => view! { <path d="M9 6v.01M9 12v.01M9 18v.01M15 6v.01M15 12v.01M15 18v.01" /> }.into_any(),
        "plus" => view! { <path d="M12 5v14M5 12h14" /> }.into_any(),
        "map" => view! { <path d="m3 6 6-3 6 3 6-3v15l-6 3-6-3-6 3zM9 3v15M15 6v15" /> }.into_any(),
        "video" => view! { <path d="M3 6h12v12H3zM15 10l6-3v10l-6-3z" /> }.into_any(),
        "copy" => view! { <path d="M9 9h11v11H9zM5 15H4V4h11v1" /> }.into_any(),
        "trash" => view! {
            <path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3" />
        }
        .into_any(),
        "search" => view! {
            <circle cx="11" cy="11" r="6.5" />
            <path d="m20 20-4-4" />
        }
        .into_any(),
        "chevron-updown" => view! { <path d="m8 9 4-4 4 4M8 15l4 4 4-4" /> }.into_any(),
        "chevron-down" => view! { <path d="m6 9 6 6 6-6" /> }.into_any(),
        "chevron-right" => view! { <path d="m9 6 6 6-6 6" /> }.into_any(),
        "push" => view! {
            <rect x="3" y="4" width="18" height="12" rx="2" />
            <path d="M8 20h8M12 16v4M12 13V8M9.5 10.5 12 8l2.5 2.5" />
        }
        .into_any(),
        "more" => view! {
            <circle cx="5" cy="12" r="1.6" fill="currentColor" />
            <circle cx="12" cy="12" r="1.6" fill="currentColor" />
            <circle cx="19" cy="12" r="1.6" fill="currentColor" />
        }
        .into_any(),
        "shapes" => view! {
            <path d="M4 4h7v7H4zM17.5 13.5a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM14 10l3.5-6 3.5 6z" />
        }
        .into_any(),
        "text" => view! { <path d="M4 7V5h16v2M12 5v14M9 19h6" /> }.into_any(),
        "pages" => view! { <path d="M8 3h11v14H8zM5 7v14h11" /> }.into_any(),
        "layers" => view! { <path d="m12 3 9 5-9 5-9-5zM3 13l9 5 9-5" /> }.into_any(),
        "eye" => view! {
            <path d="M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6-10-6-10-6z" />
            <circle cx="12" cy="12" r="3" />
        }
        .into_any(),
        "eye-off" => view! {
            <path d="M3 3l18 18M10 6.2a11 11 0 0 1 2-.2c6.5 0 10 6 10 6a17 17 0 0 1-3 3.6M6 7.5A17 17 0 0 0 2 12s3.5 6 10 6a10 10 0 0 0 4-.8" />
        }
        .into_any(),
        "lock" => view! { <path d="M6 11h12v9H6zM9 11V8a3 3 0 0 1 6 0v3" /> }.into_any(),
        "unlock" => view! { <path d="M6 11h12v9H6zM9 11V8a3 3 0 0 1 5.8-1" /> }.into_any(),
        "design" => view! { <path d="M12 20h9M16.5 3.5l4 4L8 20H4v-4z" /> }.into_any(),
        "interactive" => view! {
            <path d="M9 11V5.5a1.5 1.5 0 0 1 3 0V10m0-1.5a1.5 1.5 0 0 1 3 0V11m0-1a1.5 1.5 0 0 1 3 0v5a6 6 0 0 1-6 6h-1a6 6 0 0 1-5-2.7L4 15.5a1.5 1.5 0 0 1 2.4-1.8L9 16" />
        }
        .into_any(),
        "picture" => view! {
            <rect x="3" y="3" width="18" height="18" rx="2" />
            <circle cx="9" cy="9" r="2" />
            <path d="m21 15-3.1-3.1a2 2 0 0 0-2.8 0L6 21" />
        }
        .into_any(),
        "rectangle" => view! { <rect x="3" y="3" width="18" height="18" rx="2" /> }.into_any(),
        "circle" => view! { <circle cx="12" cy="12" r="10" /> }.into_any(),
        "line" => view! { <path d="M5 12h14" /> }.into_any(),
        "logo" => view! {
            <path d="M11.5 2.3a.5.5 0 0 1 1 0l2.3 4.7a2.1 2.1 0 0 0 1.6 1.2l5.2.8a.5.5 0 0 1 .3.9l-3.7 3.6a2.1 2.1 0 0 0-.6 1.9l.9 5.1a.5.5 0 0 1-.8.6l-4.6-2.4a2.1 2.1 0 0 0-2 0L6.4 21a.5.5 0 0 1-.8-.6l.9-5.1a2.1 2.1 0 0 0-.6-1.9L2.2 9.8a.5.5 0 0 1 .3-.9l5.1-.8a2.1 2.1 0 0 0 1.6-1.2z" />
        }
        .into_any(),
        "table" => view! {
            <rect x="3" y="3" width="18" height="18" rx="2" />
            <path d="M12 3v18M3 9h18M3 15h18" />
        }
        .into_any(),
        "smile" => view! {
            <circle cx="12" cy="12" r="10" />
            <path d="M8 14s1.5 2 4 2 4-2 4-2M9 9h.01M15 9h.01" />
        }
        .into_any(),
        "slider" => view! {
            <path d="M2 3v18M22 3v18" />
            <rect x="6" y="3" width="12" height="18" rx="2" />
        }
        .into_any(),
        "align-left" => view! { <path d="M21 5H3M15 12H3M17 19H3" /> }.into_any(),
        "align-center" => view! { <path d="M21 5H3M17 12H7M19 19H5" /> }.into_any(),
        "align-right" => view! { <path d="M21 5H3M21 12H9M21 19H7" /> }.into_any(),
        "align-justify" => view! { <path d="M3 5h18M3 12h18M3 19h18" /> }.into_any(),
        "list" => view! { <path d="M8 5h13M8 12h13M8 19h13M3 5h.01M3 12h.01M3 19h.01" /> }.into_any(),
        "list-ordered" => view! {
            <path d="M11 5h10M11 12h10M11 19h10M4 4h1v5M4 9h2M6 18H4c0-1 2-2 2-3s-1-1.5-2-1" />
        }
        .into_any(),
        _ => ().into_any(),
    };
    view! {
        <svg
            class="fx-icon"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
        >
            {shapes}
        </svg>
    }
}
