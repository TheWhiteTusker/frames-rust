//! Autosave that outlives the screen it started on, so leaving never loses an edit.
//!
//! Every edit goes straight into an outbox here (not into the editor's own state). It is sent
//! after a short pause, or at once when the screen is left, and with a request that survives the
//! page when the tab is closed or reloaded. One request at a time per document part, so an older
//! save can never land on top of a newer one.

use leptos::{
    prelude::{set_timeout, window},
    task::spawn_local,
    wasm_bindgen::{closure::Closure, JsCast, JsValue},
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc, time::Duration};

const PAUSE: Duration = Duration::from_millis(800);
const RETRY: Duration = Duration::from_secs(5);
/// Browsers refuse to carry a bigger body past the end of the page.
const LAST_REQUEST_LIMIT: usize = 60_000;

/// What has not reached the server yet.
#[derive(Default)]
pub struct Outbox {
    /// The newest edit, not yet sent.
    pending: Option<String>,
    /// The one being sent.
    sending: Option<String>,
    failed: bool,
}

impl Outbox {
    pub fn put(&mut self, body: String) {
        self.pending = Some(body);
    }

    /// The next request to make, if none is under way.
    pub fn take(&mut self) -> Option<String> {
        if self.sending.is_some() {
            return None;
        }
        self.sending = self.pending.take();
        self.sending.clone()
    }

    /// The request under way finished. A failed one is kept, unless a newer edit replaces it.
    pub fn done(&mut self, ok: bool) {
        let sent = self.sending.take();
        self.failed = !ok;
        if !ok && self.pending.is_none() {
            self.pending = sent;
        }
    }

    /// Drops an edit that should no longer be sent.
    pub fn cancel(&mut self) {
        self.pending = None;
        self.failed = false;
    }

    /// The newest thing the server may not have.
    pub fn unsaved(&self) -> Option<&str> {
        self.pending.as_deref().or(self.sending.as_deref())
    }

    pub fn failed(&self) -> bool {
        self.failed
    }
}

#[derive(Clone, PartialEq)]
pub enum Status {
    Waiting,
    Saving,
    Saved,
    Failed(String),
}

type Watcher = Rc<dyn Fn(Status)>;

#[derive(Default)]
struct Doc {
    url: String,
    out: Outbox,
    /// The screen showing this document, while there is one.
    watch: Option<Watcher>,
    then: Vec<Box<dyn FnOnce()>>,
    timer: u32,
}

thread_local! {
    static DOCS: RefCell<BTreeMap<String, Doc>> = const { RefCell::new(BTreeMap::new()) };
}

fn with<R>(key: &str, f: impl FnOnce(&mut Doc) -> R) -> R {
    DOCS.with(|d| f(d.borrow_mut().entry(key.to_string()).or_default()))
}

fn tell(key: &str, status: Status) {
    // Not called while the outbox is borrowed: the screen may queue another edit in reply.
    if let Some(watch) = with(key, |d| d.watch.clone()) {
        watch(status);
    }
}

/// Shows this document's save state on a screen.
pub fn watch(key: &str, f: impl Fn(Status) + 'static) {
    with(key, |d| d.watch = Some(Rc::new(f)));
}

/// An edit: `body` is the whole request to `url`. Sent after a short pause.
pub fn edit(key: &str, url: &str, body: String) {
    let mine = with(key, |d| {
        d.url = url.to_string();
        d.out.put(body);
        d.timer += 1;
        d.timer
    });
    tell(key, Status::Waiting);
    let key = key.to_string();
    set_timeout(
        move || {
            if with(&key, |d| d.timer) == mine {
                send(&key);
            }
        },
        PAUSE,
    );
}

/// Sends what is waiting, now.
pub fn send(key: &str) {
    let Some((url, body)) = with(key, |d| d.out.take().map(|b| (d.url.clone(), b))) else {
        run_if_saved(key);
        return;
    };
    tell(key, Status::Saving);
    let key = key.to_string();
    spawn_local(async move {
        let result = crate::api::put_json(&url, body).await;
        let more = with(&key, |d| {
            d.out.done(result.is_ok());
            d.out.unsaved().is_some()
        });
        match result {
            // An edit made meanwhile goes next.
            Ok(()) if more => send(&key),
            Ok(()) => {
                tell(&key, Status::Saved);
                run_if_saved(&key);
            }
            Err(e) => failed(&key, e),
        }
    });
}

fn failed(key: &str, error: String) {
    tell(key, Status::Failed(error.clone()));
    // Left behind: nothing on screen shows it, so say so once and keep trying.
    let left = with(key, |d| {
        let left = d.watch.is_none();
        if left {
            d.watch = Some(Rc::new(|_| {}));
        }
        left
    });
    if left {
        let _ = window().alert_with_message(&format!(
            "Your last changes are not saved yet: {error}\nKeep this tab open; saving is retried."
        ));
        retry_later(key.to_string());
    }
}

fn retry_later(key: String) {
    set_timeout(
        move || {
            if with(&key, |d| d.out.unsaved().is_some()) {
                send(&key);
                retry_later(key);
            }
        },
        RETRY,
    );
}

/// The screen is going away: send at once and stop reporting to it.
pub fn leave(key: &str) {
    with(key, |d| d.watch = None);
    send(key);
}

/// Drops an unsent edit (an emptied name is not a name).
pub fn cancel(key: &str) {
    with(key, |d| {
        d.timer += 1;
        d.out.cancel();
    });
}

/// The request body the server may not have yet, so a reopened screen can start from it.
pub fn unsaved(key: &str) -> Option<String> {
    with(key, |d| d.out.unsaved().map(String::from))
}

/// Runs `f` once everything queued for this document has been saved.
pub fn when_saved(key: &str, f: impl FnOnce() + 'static) {
    with(key, |d| d.then.push(Box::new(f)));
    send(key);
}

fn run_if_saved(key: &str) {
    let ready = with(key, |d| {
        if d.out.unsaved().is_some() {
            Vec::new()
        } else {
            std::mem::take(&mut d.then)
        }
    });
    for f in ready {
        f();
    }
}

/// A request the browser finishes even though the page is gone. False if it is too big for that.
fn send_past_the_page(url: &str, body: &str) -> bool {
    if body.len() > LAST_REQUEST_LIMIT {
        return false;
    }
    let object = |pairs: &[(&str, JsValue)]| {
        let o = js_sys::Object::new();
        for (name, value) in pairs {
            let _ = js_sys::Reflect::set(&o, &(*name).into(), value);
        }
        JsValue::from(o)
    };
    let headers = object(&[("content-type", "application/json".into())]);
    let init = object(&[
        ("method", "PUT".into()),
        ("headers", headers),
        ("body", body.into()),
        ("keepalive", true.into()),
    ]);
    js_sys::Reflect::get(&window(), &"fetch".into())
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
        .is_some_and(|fetch| {
            fetch
                .call2(&window(), &frames_render::api_url(url).into(), &init)
                .is_ok()
        })
}

/// Sends everything unsaved as the page goes. True if the person should be asked to stay: a save
/// had already failed, or something is too big to send this way.
fn flush_all() -> bool {
    let waiting: Vec<(String, String, String, bool)> = DOCS.with(|docs| {
        docs.borrow()
            .iter()
            .filter_map(|(key, d)| {
                let body = d.out.unsaved()?.to_string();
                Some((key.clone(), d.url.clone(), body, d.out.failed()))
            })
            .collect()
    });
    let mut stay = false;
    for (key, url, body, had_failed) in waiting {
        let sent = send_past_the_page(&url, &body);
        if had_failed || !sent {
            stay = true;
            send(&key);
        }
    }
    stay
}

/// Listens for the tab being closed or reloaded. Once, when the app starts.
pub fn install() {
    for name in ["beforeunload", "pagehide"] {
        let handler =
            Closure::<dyn FnMut(leptos::web_sys::Event)>::new(move |e: leptos::web_sys::Event| {
                if flush_all() && name == "beforeunload" {
                    e.prevent_default();
                    let _ = js_sys::Reflect::set(&e, &"returnValue".into(), &"unsaved".into());
                }
            });
        let _ = window().add_event_listener_with_callback(name, handler.as_ref().unchecked_ref());
        handler.forget();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_always_has_the_newest_edit_to_send() {
        let mut out = Outbox::default();
        assert_eq!(out.unsaved(), None);
        out.put("one".into());
        // Left before the pause was over.
        assert_eq!(out.unsaved(), Some("one"));
        assert_eq!(out.take().as_deref(), Some("one"));
        // Edited again while the first save is under way: not sent alongside it, but kept.
        out.put("two".into());
        assert_eq!(out.take(), None);
        assert_eq!(out.unsaved(), Some("two"));
        out.done(true);
        assert_eq!(out.take().as_deref(), Some("two"));
        out.done(true);
        assert_eq!(out.unsaved(), None);
    }

    #[test]
    fn a_failed_save_keeps_the_edit() {
        let mut out = Outbox::default();
        out.put("one".into());
        out.take();
        out.done(false);
        assert!(out.failed());
        assert_eq!(out.unsaved(), Some("one"));
        // A newer edit replaces the failed one.
        out.put("two".into());
        assert_eq!(out.take().as_deref(), Some("two"));
        out.done(true);
        assert!(!out.failed() && out.unsaved().is_none());
    }
}
