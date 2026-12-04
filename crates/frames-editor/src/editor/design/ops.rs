//! Changes to a page's elements: what each command does to the content.

use super::geom::Rect;
use frames_core::{DesignFrame, Element, ElementKind, Page};
use uuid::Uuid;

/// An element's box in the frame's pixels.
pub fn rect(f: &DesignFrame, e: &Element) -> Rect {
    let (w, h) = (f64::from(f.width), f64::from(f.height));
    Rect::new(
        f64::from(e.x) / 100.0 * w,
        f64::from(e.y) / 100.0 * h,
        f64::from(e.w) / 100.0 * w,
        f64::from(e.h) / 100.0 * h,
    )
}

/// Puts an element's box back from pixels. It may reach past the page.
pub fn set_rect(size: (u32, u32), e: &mut Element, r: Rect) {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    e.w = ((r.w / w * 100.0) as f32).clamp(0.5, 500.0);
    e.h = ((r.h / h * 100.0) as f32).clamp(0.5, 500.0);
    e.x = (r.x / w * 100.0) as f32;
    e.y = (r.y / h * 100.0) as f32;
}

pub fn find(page: &Page, id: Uuid) -> Option<&Element> {
    page.elements.iter().find(|e| e.id == id)
}

/// The ids plus everything grouped with any of them, in the page's order.
pub fn with_groups(page: &Page, ids: &[Uuid]) -> Vec<Uuid> {
    let groups: Vec<Uuid> = page
        .elements
        .iter()
        .filter(|e| ids.contains(&e.id))
        .filter_map(|e| e.group)
        .collect();
    page.elements
        .iter()
        .filter(|e| ids.contains(&e.id) || e.group.is_some_and(|g| groups.contains(&g)))
        .map(|e| e.id)
        .collect()
}

/// Adds or takes away a set (a click with Shift).
pub fn toggle(selected: &mut Vec<Uuid>, these: &[Uuid]) {
    if these.iter().all(|id| selected.contains(id)) {
        selected.retain(|id| !these.contains(id));
    } else {
        selected.extend(
            these
                .iter()
                .filter(|id| !selected.contains(id))
                .copied()
                .collect::<Vec<_>>(),
        );
    }
}

/// Removes them, leaving locked ones. Returns whether anything went.
pub fn remove(page: &mut Page, ids: &[Uuid]) -> bool {
    let before = page.elements.len();
    page.elements.retain(|e| e.locked || !ids.contains(&e.id));
    page.elements.len() != before
}

/// Copies of `elements` with ids of their own, still grouped among themselves.
fn fresh(elements: &[Element], shift: f32) -> Vec<Element> {
    let mut groups: Vec<(Uuid, Uuid)> = Vec::new();
    elements
        .iter()
        .map(|e| {
            let mut copy = e.clone();
            copy.id = Uuid::new_v4();
            copy.locked = false;
            copy.group = e
                .group
                .map(|old| match groups.iter().find(|(o, _)| *o == old) {
                    Some((_, new)) => *new,
                    None => {
                        let new = Uuid::new_v4();
                        groups.push((old, new));
                        new
                    }
                });
            copy.x += shift;
            copy.y += shift;
            copy
        })
        .collect()
}

/// Puts copies on top of the page, nudged aside if the originals are there. Returns their ids.
pub fn paste(page: &mut Page, elements: &[Element]) -> Vec<Uuid> {
    let here = elements.iter().any(|e| {
        page.elements
            .iter()
            .any(|o| o.x == e.x && o.y == e.y && o.w == e.w)
    });
    let copies = fresh(elements, if here { 3.0 } else { 0.0 });
    let ids = copies.iter().map(|e| e.id).collect();
    page.elements.extend(copies);
    ids
}

pub fn picked(page: &Page, ids: &[Uuid]) -> Vec<Element> {
    page.elements
        .iter()
        .filter(|e| ids.contains(&e.id))
        .cloned()
        .collect()
}

/// Moves them in front of everything (or behind), keeping their order among themselves.
pub fn restack(page: &mut Page, ids: &[Uuid], front: bool) {
    let (mut these, mut rest): (Vec<_>, Vec<_>) =
        page.elements.drain(..).partition(|e| ids.contains(&e.id));
    if front {
        rest.append(&mut these);
        page.elements = rest;
    } else {
        these.append(&mut rest);
        page.elements = these;
    }
}

pub fn group(page: &mut Page, ids: &[Uuid]) {
    let new = Uuid::new_v4();
    for e in page.elements.iter_mut().filter(|e| ids.contains(&e.id)) {
        e.group = Some(new);
    }
}

pub fn ungroup(page: &mut Page, ids: &[Uuid]) {
    for e in page.elements.iter_mut().filter(|e| ids.contains(&e.id)) {
        e.group = None;
    }
}

/// True when they are one group and nothing else.
pub fn is_one_group(page: &Page, ids: &[Uuid]) -> bool {
    let mut groups = page
        .elements
        .iter()
        .filter(|e| ids.contains(&e.id))
        .map(|e| e.group);
    match groups.next() {
        Some(Some(first)) => groups.all(|g| g == Some(first)),
        _ => false,
    }
}

/// The picture frame on top at a point (in pixels), which a dropped picture fills.
pub fn frame_at(f: &DesignFrame, page: &Page, point: (f64, f64)) -> Option<Uuid> {
    page.elements
        .iter()
        .rev()
        .filter(|e| !e.hidden && !e.locked && matches!(e.kind, ElementKind::Image { .. }))
        .find(|e| {
            let r = rect(f, e).turned(f64::from(e.rotation));
            (r.x..=r.right()).contains(&point.0) && (r.y..=r.bottom()).contains(&point.1)
        })
        .map(|e| e.id)
}

/// Takes the one at `from` and puts it where the one at `to` is.
pub fn move_item<T>(list: &mut Vec<T>, from: usize, to: usize) {
    if from < list.len() && to < list.len() && from != to {
        let item = list.remove(from);
        list.insert(to, item);
    }
}

/// A copy of a page with ids of its own, its groups kept.
pub fn copy_page(page: &Page) -> Page {
    let mut copy = page.clone();
    copy.id = Uuid::new_v4();
    copy.elements = fresh(&page.elements, 0.0);
    // A copy of a page is the same page: what was locked stays locked.
    for (new, old) in copy.elements.iter_mut().zip(&page.elements) {
        new.locked = old.locked;
    }
    copy
}

#[cfg(test)]
mod tests {
    use super::*;
    use frames_core::{ShapeKind, Theme};

    #[test]
    fn things_move_to_where_they_are_dropped_and_page_copies_are_their_own() {
        let mut list = vec![1, 2, 3, 4];
        move_item(&mut list, 0, 2);
        assert_eq!(list, vec![2, 3, 1, 4]);
        move_item(&mut list, 3, 0);
        assert_eq!(list, vec![4, 2, 3, 1]);
        move_item(&mut list, 1, 9);
        assert_eq!(list, vec![4, 2, 3, 1]);
        let (mut p, ids) = page(2);
        group(&mut p, &ids);
        p.elements[0].locked = true;
        let copy = copy_page(&p);
        assert_ne!(copy.id, p.id);
        assert_ne!(copy.elements[0].id, ids[0]);
        assert!(copy.elements[0].locked && !copy.elements[1].locked);
        assert_eq!(copy.elements[0].group, copy.elements[1].group);
        assert_ne!(copy.elements[0].group, p.elements[0].group);
    }

    fn shape() -> Element {
        Element::new(ElementKind::Shape {
            shape: ShapeKind::Rect,
            fill: String::new(),
            ink: None,
            hollow: false,
            radius: 0,
            weight: 0,
            border_ink: None,
            border_color: String::new(),
        })
    }

    fn page(n: usize) -> (Page, Vec<Uuid>) {
        let mut p = Page::new("p");
        p.elements = (0..n).map(|_| shape()).collect();
        let ids = p.elements.iter().map(|e| e.id).collect();
        (p, ids)
    }

    #[test]
    fn a_group_is_selected_copied_and_undone_together() {
        let (mut p, ids) = page(3);
        group(&mut p, &ids[..2]);
        assert_eq!(with_groups(&p, &ids[1..2]), ids[..2].to_vec());
        assert!(is_one_group(&p, &ids[..2]));
        assert!(!is_one_group(&p, &ids));
        let elements = picked(&p, &ids[..2]);
        let copies = paste(&mut p, &elements);
        assert_eq!(p.elements.len(), 5);
        let copy_group = find(&p, copies[0]).unwrap().group;
        assert!(copy_group.is_some() && copy_group != find(&p, ids[0]).unwrap().group);
        assert_eq!(copy_group, find(&p, copies[1]).unwrap().group);
        assert_eq!(
            find(&p, copies[0]).unwrap().x,
            find(&p, ids[0]).unwrap().x + 3.0
        );
        ungroup(&mut p, &ids);
        assert_eq!(with_groups(&p, &ids[1..2]), ids[1..2].to_vec());
    }

    #[test]
    fn locked_elements_stay_and_stacking_keeps_the_order() {
        let (mut p, ids) = page(3);
        restack(&mut p, &ids[..2], true);
        let order: Vec<_> = p.elements.iter().map(|e| e.id).collect();
        assert_eq!(order, vec![ids[2], ids[0], ids[1]]);
        restack(&mut p, &ids[1..2], false);
        assert_eq!(p.elements[0].id, ids[1]);
        p.elements[0].locked = true;
        assert!(!remove(&mut p, &ids[1..2]));
        assert!(remove(&mut p, &ids));
        assert_eq!(p.elements.len(), 1);
        let mut picked = vec![ids[0]];
        toggle(&mut picked, &ids[..2]);
        assert_eq!(picked, ids[..2].to_vec());
        toggle(&mut picked, &ids[..2]);
        assert!(picked.is_empty());
    }

    #[test]
    fn boxes_go_to_pixels_and_back_and_may_leave_the_page() {
        let f = DesignFrame::new(1000, 500, Theme::default());
        let mut e = shape();
        set_rect((1000, 500), &mut e, Rect::new(100.0, 50.0, 200.0, 100.0));
        assert_eq!((e.x, e.y, e.w, e.h), (10.0, 10.0, 20.0, 20.0));
        assert_eq!(rect(&f, &e), Rect::new(100.0, 50.0, 200.0, 100.0));
        set_rect((1000, 500), &mut e, Rect::new(-50.0, 480.0, 200.0, 100.0));
        assert_eq!((e.x, e.y), (-5.0, 96.0));
    }
}
