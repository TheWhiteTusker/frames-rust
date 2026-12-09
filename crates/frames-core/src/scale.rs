//! One type scale for everything inside a frame, by the size of the screen, so headings and cards
//! stay in proportion in every style.

/// Sizes in the frame's own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContentScale {
    /// 1.0 on a screen whose short side is 1080 px.
    pub unit: f64,
    pub heading: f64,
    pub subheading: f64,
    pub card_title: f64,
    pub card_text: f64,
    /// Years, step numbers, filter names.
    pub label: f64,
}

impl ContentScale {
    pub fn of(width: u32, height: u32) -> Self {
        let unit = f64::from(width.min(height)) / 1080.0;
        Self {
            unit,
            heading: 60.0 * unit,
            subheading: 30.0 * unit,
            card_title: 32.0 * unit,
            card_text: 24.0 * unit,
            label: 24.0 * unit,
        }
    }

    /// The scale as CSS variables.
    pub fn css(&self) -> String {
        format!(
            "--fu:{:.4}px;--fs-heading:{:.1}px;--fs-sub:{:.1}px;--fs-card:{:.1}px;--fs-text:{:.1}px;--fs-label:{:.1}px;",
            self.unit,
            self.heading,
            self.subheading,
            self.card_title,
            self.card_text,
            self.label
        )
    }
}

/// About how many lines `text` takes when wrapped to `width` at `size`, from an average letter
/// width a little on the wide side. Empty text takes none.
pub fn text_lines(text: &str, width: f64, size: f64) -> usize {
    let per = ((width / (size * 0.55)).floor() as usize).max(1);
    let (mut lines, mut used) = (0, 0);
    for word in text.split_whitespace() {
        let long = word.chars().count();
        if lines > 0 && used + 1 + long <= per {
            used += 1 + long;
        } else {
            lines += long.div_ceil(per).max(1);
            used = (long - 1) % per + 1;
        }
    }
    lines
}

/// How much smaller `text` must be set so that, wrapped, it is not cut off by its box: 1.0 when it
/// fits, or is a single line anyway. Never less than half.
pub fn fit_text(text: &str, width: f64, height: f64, size: f64) -> f64 {
    let mut factor = 1.0;
    while factor > 0.5 {
        let now = size * factor;
        let lines: usize = text
            .split('\n')
            .map(|part| text_lines(part, width, now).max(1))
            .sum();
        if lines <= 1 || lines as f64 * now * 1.35 <= height {
            break;
        }
        factor -= 0.05;
    }
    factor
}

/// How a showcase grid is laid out: cards across, and the height of a card's picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShowcaseGrid {
    pub columns: usize,
    pub cover_h: f64,
}

/// Cards follow the screen and the number of items: few items make bigger cards (never fewer than
/// three across on a wide screen), and up to two rows are in view without scrolling.
pub fn showcase_grid(width: u32, height: u32, items: usize) -> ShowcaseGrid {
    let scale = ContentScale::of(width, height);
    let (w, h, u) = (f64::from(width), f64::from(height), scale.unit);
    let across = (w / (460.0 * u)).floor().max(1.0) as usize;
    let columns = if height > width {
        if items <= 3 {
            1
        } else {
            2
        }
    } else {
        // Six items sit better three by two than four and two.
        let most = if items > 4 && items <= 6 { 3 } else { across };
        items.clamp(3, most.clamp(3, 6))
    };
    let rows = items
        .div_ceil(columns)
        .clamp(1, if height > width { 3 } else { 2 });
    // `head` is what the heading and the screen's margins take; `words` is a card under its picture
    // with a two-line title.
    let (gap, head, words) = (32.0 * u, 264.0 * u, 168.0 * u);
    let card_w = (w - 144.0 * u - gap * (columns - 1) as f64) / columns as f64;
    let room = (h - head - gap * (rows - 1) as f64) / rows as f64 - words;
    ShowcaseGrid {
        columns,
        cover_h: (card_w * 0.625).min(room).max(120.0 * u),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_follows_the_short_side_and_keeps_its_proportions() {
        let hd = ContentScale::of(1920, 1080);
        assert_eq!(ContentScale::of(3840, 2160).heading, hd.heading * 2.0);
        assert_eq!(ContentScale::of(1080, 1920), hd);
        assert!(hd.heading / hd.card_title < 2.0 && hd.card_title > hd.card_text);
    }

    #[test]
    fn long_text_is_given_more_lines() {
        assert_eq!(text_lines("", 300.0, 24.0), 0);
        assert_eq!(text_lines("Short", 300.0, 24.0), 1);
        let long = "Every brief is a problem to explore, not an instruction to follow.";
        assert!(text_lines(long, 300.0, 24.0) >= 3);
        assert_eq!(text_lines(long, 3000.0, 24.0), 1);
    }

    #[test]
    fn fewer_items_make_bigger_cards_and_two_rows_fit() {
        let few = showcase_grid(1920, 1080, 3);
        let many = showcase_grid(1920, 1080, 8);
        assert_eq!((few.columns, many.columns), (3, 4));
        assert!(few.cover_h > many.cover_h);
        assert_eq!(showcase_grid(1920, 1080, 6).columns, 3);
        assert_eq!(showcase_grid(1080, 1920, 6).columns, 2);
        for n in 1..12 {
            let g = showcase_grid(1920, 1080, n);
            let rows = n.div_ceil(g.columns).min(2) as f64;
            let tall = rows * (g.cover_h + 168.0) + 32.0 * (rows - 1.0) + 264.0;
            assert!(tall <= 1080.5, "{n} items");
        }
    }
}

#[cfg(test)]
mod fit_tests {
    use super::*;

    #[test]
    fn a_title_too_long_for_its_box_is_set_smaller() {
        // 40.5% by 11% of a 1920 by 1080 screen, at the heading size.
        assert_eq!(fit_text("How we work", 778.0, 119.0, 60.0), 1.0);
        let long = fit_text("Collins Aerospace Experience Centre", 778.0, 119.0, 60.0);
        assert!(long < 0.8 && long > 0.5);
    }
}
