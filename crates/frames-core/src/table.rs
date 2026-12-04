//! A table in a design: rows and columns of text cells, some of them merged.

use crate::{Align, Ink, Theme};
use serde::{Deserialize, Serialize};

/// The most rows, and the most columns, a new or edited table can have.
pub const MAX_TRACKS: usize = 10;
/// Imported tables may be bigger than the editor makes them.
const MAX_IMPORTED: usize = 60;
/// No row or column gets thinner than this share of the whole.
const MIN_SHARE: f32 = 0.02;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Borders {
    #[default]
    All,
    Outer,
    None,
}

fn one() -> u32 {
    1
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Cell {
    pub text: String,
    /// A brand colour behind the text. Wins over `fill`.
    pub ink: Option<Ink>,
    /// A loose fill (imported tables).
    pub fill: String,
    /// A loose text colour (imported tables). `None`: whatever reads.
    pub color: Option<String>,
    pub align: Align,
    pub bold: bool,
    /// Pixels; `None` follows the table.
    pub size: Option<u32>,
    /// One of the bundled fonts; `None` follows the brand.
    pub font: Option<String>,
    /// How many columns and rows this cell reaches over. The cells under it are not drawn.
    #[serde(default = "one")]
    pub across: u32,
    #[serde(default = "one")]
    pub down: u32,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            text: String::new(),
            ink: None,
            fill: String::new(),
            color: None,
            align: Align::Left,
            bold: false,
            size: None,
            font: None,
            across: 1,
            down: 1,
        }
    }
}

impl Cell {
    /// The cell's own fill, if it has one.
    pub fn fill_colour(&self, theme: &Theme) -> Option<String> {
        self.ink
            .and_then(|i| theme.ink(i))
            .map(str::to_string)
            .or_else(|| (!self.fill.is_empty()).then(|| self.fill.clone()))
    }
}

/// A block of cells, both corners included: top, left, bottom, right.
pub type Block = (usize, usize, usize, usize);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Table {
    /// Column widths and row heights as shares; only their proportions matter.
    pub cols: Vec<f32>,
    pub rows: Vec<f32>,
    /// Row by row.
    pub cells: Vec<Cell>,
    /// Text size in pixels of the frame.
    pub size: u32,
    pub borders: Borders,
    pub border_ink: Option<Ink>,
    pub border_color: String,
    pub border_width: u32,
}

impl Table {
    pub fn new(rows: usize, cols: usize, size: u32) -> Self {
        let (rows, cols) = (rows.clamp(1, MAX_TRACKS), cols.clamp(1, MAX_TRACKS));
        Self {
            cols: vec![1.0; cols],
            rows: vec![1.0; rows],
            cells: vec![Cell::default(); rows * cols],
            size,
            border_width: 2,
            ..Self::default()
        }
    }

    /// Makes the pieces agree with each other, whatever was loaded.
    pub fn validate(&mut self) {
        for tracks in [&mut self.cols, &mut self.rows] {
            tracks.truncate(MAX_IMPORTED);
            if tracks.is_empty() {
                tracks.push(1.0);
            }
            for t in tracks.iter_mut() {
                *t = if t.is_finite() { t.max(0.001) } else { 1.0 };
            }
        }
        let (rows, cols) = (self.rows.len(), self.cols.len());
        self.cells.resize(rows * cols, Cell::default());
        for (i, cell) in self.cells.iter_mut().enumerate() {
            cell.across = cell.across.clamp(1, (cols - i % cols) as u32);
            cell.down = cell.down.clamp(1, (rows - i / cols) as u32);
        }
        self.size = self.size.clamp(8, 600);
        self.border_width = self.border_width.min(40);
    }

    pub fn cell(&self, r: usize, c: usize) -> Option<&Cell> {
        (c < self.cols.len())
            .then(|| self.cells.get(r * self.cols.len() + c))
            .flatten()
    }

    pub fn cell_mut(&mut self, r: usize, c: usize) -> Option<&mut Cell> {
        let cols = self.cols.len();
        (c < cols)
            .then(|| self.cells.get_mut(r * cols + c))
            .flatten()
    }

    fn block_of(&self, r: usize, c: usize) -> Block {
        let cell = &self.cells[r * self.cols.len() + c];
        (
            r,
            c,
            r + cell.down as usize - 1,
            c + cell.across as usize - 1,
        )
    }

    /// The cell that is drawn at this place: itself, or the merged cell over it.
    pub fn anchor(&self, r: usize, c: usize) -> (usize, usize) {
        for ar in 0..=r.min(self.rows.len() - 1) {
            for ac in 0..=c.min(self.cols.len() - 1) {
                let (.., bottom, right) = self.block_of(ar, ac);
                if (ar, ac) != (r, c) && bottom >= r && right >= c {
                    return (ar, ac);
                }
            }
        }
        (r, c)
    }

    /// The cells that are drawn, row by row.
    pub fn shown(&self) -> Vec<(usize, usize)> {
        (0..self.rows.len())
            .flat_map(|r| (0..self.cols.len()).map(move |c| (r, c)))
            .filter(|&(r, c)| self.anchor(r, c) == (r, c))
            .collect()
    }

    /// The drawn cell after (or before) this one, as Tab moves.
    pub fn next(&self, from: (usize, usize), back: bool) -> Option<(usize, usize)> {
        let shown = self.shown();
        let at = shown
            .iter()
            .position(|&p| p == self.anchor(from.0, from.1))?;
        let to = match back {
            true => at.checked_sub(1)?,
            false => at + 1,
        };
        shown.get(to).copied()
    }

    /// The cell under a point given as fractions of the table's width and height.
    pub fn cell_at(&self, x: f32, y: f32) -> (usize, usize) {
        let find = |tracks: &[f32], at: f32| {
            let all: f32 = tracks.iter().sum();
            let mut edge = 0.0;
            tracks
                .iter()
                .position(|t| {
                    edge += t / all;
                    at < edge
                })
                .unwrap_or(tracks.len() - 1)
        };
        self.anchor(find(&self.rows, y), find(&self.cols, x))
    }

    /// The smallest block holding both places that does not cut through a merged cell.
    pub fn block(&self, a: (usize, usize), b: (usize, usize)) -> Block {
        let (mut top, mut left) = (a.0.min(b.0), a.1.min(b.1));
        let (mut bottom, mut right) = (a.0.max(b.0), a.1.max(b.1));
        loop {
            let before = (top, left, bottom, right);
            for r in 0..self.rows.len() {
                for c in 0..self.cols.len() {
                    let (t, l, b, rt) = self.block_of(r, c);
                    let touches = t <= bottom && b >= top && l <= right && rt >= left;
                    if touches && self.anchor(r, c) == (r, c) {
                        (top, left) = (top.min(t), left.min(l));
                        (bottom, right) = (bottom.max(b), right.max(rt));
                    }
                }
            }
            if before == (top, left, bottom, right) {
                return before;
            }
        }
    }

    /// One cell over the whole block, keeping every cell's words.
    pub fn merge(&mut self, (top, left, bottom, right): Block) {
        if bottom >= self.rows.len() || right >= self.cols.len() {
            return;
        }
        let mut words = Vec::new();
        for r in top..=bottom {
            for c in left..=right {
                if let Some(cell) = self.cell_mut(r, c) {
                    let text = std::mem::take(&mut cell.text);
                    if !text.trim().is_empty() {
                        words.push(text);
                    }
                    (cell.across, cell.down) = (1, 1);
                }
            }
        }
        if let Some(cell) = self.cell_mut(top, left) {
            cell.text = words.join(" ");
            cell.across = (right - left + 1) as u32;
            cell.down = (bottom - top + 1) as u32;
        }
    }

    pub fn unmerge(&mut self, r: usize, c: usize) {
        if let Some(cell) = self.cell_mut(r, c) {
            (cell.across, cell.down) = (1, 1);
        }
    }

    /// A new empty row before row `at`, looking like its neighbour. False when it cannot be.
    /// The editor stops at `MAX_TRACKS`.
    pub fn insert_row(&mut self, at: usize) -> bool {
        let (rows, cols) = (self.rows.len(), self.cols.len());
        if rows >= MAX_IMPORTED || at > rows {
            return false;
        }
        let like = at.min(rows - 1);
        let new: Vec<Cell> = (0..cols)
            .map(|c| blank(&self.cells[like * cols + c]))
            .collect();
        // A merged cell the new row falls inside reaches one further.
        for r in 0..at {
            for c in 0..cols {
                let cell = &mut self.cells[r * cols + c];
                if r + (cell.down as usize) > at {
                    cell.down += 1;
                }
            }
        }
        self.rows.insert(at, self.rows[like]);
        self.cells.splice(at * cols..at * cols, new);
        true
    }

    pub fn delete_row(&mut self, at: usize) -> bool {
        let (rows, cols) = (self.rows.len(), self.cols.len());
        if rows < 2 || at >= rows {
            return false;
        }
        for c in 0..cols {
            for r in 0..at {
                let cell = &mut self.cells[r * cols + c];
                if r + (cell.down as usize) > at {
                    cell.down -= 1;
                }
            }
            // A merged cell starting here moves down a row.
            let going = self.cells[at * cols + c].clone();
            if going.down > 1 {
                self.cells[(at + 1) * cols + c] = Cell {
                    down: going.down - 1,
                    ..going
                };
            }
        }
        self.rows.remove(at);
        self.cells.drain(at * cols..(at + 1) * cols);
        true
    }

    /// Rows and columns changed over, so column work is row work.
    fn turned(&self) -> Self {
        let (rows, cols) = (self.rows.len(), self.cols.len());
        let cells = (0..cols)
            .flat_map(|c| (0..rows).map(move |r| (r, c)))
            .map(|(r, c)| {
                let cell = self.cells[r * cols + c].clone();
                Cell {
                    across: cell.down,
                    down: cell.across,
                    ..cell
                }
            })
            .collect();
        Self {
            cols: self.rows.clone(),
            rows: self.cols.clone(),
            cells,
            ..self.clone()
        }
    }

    pub fn insert_col(&mut self, at: usize) -> bool {
        let mut turned = self.turned();
        let done = turned.insert_row(at);
        *self = turned.turned();
        done
    }

    pub fn delete_col(&mut self, at: usize) -> bool {
        let mut turned = self.turned();
        let done = turned.delete_row(at);
        *self = turned.turned();
        done
    }

    /// Move the border after column (or row) `at` by a share of the whole table; the two beside it
    /// give and take, so the table stays the same size.
    pub fn drag_border(&mut self, column: bool, at: usize, by: f32) {
        let tracks = if column {
            &mut self.cols
        } else {
            &mut self.rows
        };
        if at + 1 >= tracks.len() {
            return;
        }
        let all: f32 = tracks.iter().sum();
        let (a, b) = (tracks[at], tracks[at + 1]);
        let min = (MIN_SHARE * all).min((a + b) / 2.0);
        let to = (a + by * all).clamp(min, a + b - min);
        tracks[at] = to;
        tracks[at + 1] = a + b - to;
    }
}

/// An empty cell that looks like another.
fn blank(like: &Cell) -> Cell {
    Cell {
        text: String::new(),
        across: 1,
        down: 1,
        ..like.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lettered(rows: usize, cols: usize) -> Table {
        let mut t = Table::new(rows, cols, 24);
        for (i, cell) in t.cells.iter_mut().enumerate() {
            cell.text = char::from(b'a' + i as u8).to_string();
        }
        t
    }

    fn words(t: &Table) -> Vec<&str> {
        t.shown()
            .iter()
            .map(|&(r, c)| t.cell(r, c).unwrap().text.as_str())
            .collect()
    }

    #[test]
    fn rows_and_columns_come_and_go() {
        let mut t = lettered(2, 2);
        assert!(t.insert_row(1) && t.insert_col(2));
        assert_eq!(words(&t), ["a", "b", "", "", "", "", "c", "d", ""]);
        assert!(t.delete_row(1) && t.delete_col(0));
        assert_eq!(words(&t), ["b", "", "d", ""]);
        let mut full = Table::new(10, 1, 24);
        assert!(!full.delete_col(0));
        full.validate();
        assert_eq!(full.cells.len(), 10);
    }

    #[test]
    fn merged_cells_are_skipped_grow_and_come_apart() {
        let mut t = lettered(3, 3);
        let block = t.block((0, 0), (1, 1));
        t.merge(block);
        assert_eq!(words(&t), ["a b d e", "c", "f", "g", "h", "i"]);
        assert_eq!(t.anchor(1, 1), (0, 0));
        assert_eq!(t.next((0, 0), false), Some((0, 2)));
        assert_eq!(t.next((0, 2), true), Some((0, 0)));
        assert_eq!(t.next((0, 0), true), None);
        // A block that touches the merged cell takes all of it.
        assert_eq!(t.block((1, 1), (2, 1)), (0, 0, 2, 1));
        // A row put inside it makes it taller; taking its first row keeps its words.
        t.insert_row(1);
        assert_eq!(t.cell(0, 0).unwrap().down, 3);
        t.delete_row(0);
        assert_eq!(t.cell(0, 0).unwrap().down, 2);
        assert_eq!(t.cell(0, 0).unwrap().text, "a b d e");
        t.insert_col(1);
        assert_eq!(t.cell(0, 0).unwrap().across, 3);
        t.unmerge(0, 0);
        assert_eq!(t.shown().len(), t.cells.len());
    }

    #[test]
    fn borders_drag_without_changing_the_whole_and_points_find_cells() {
        let mut t = Table::new(2, 4, 24);
        t.drag_border(true, 0, 0.125);
        assert_eq!(t.cols, [1.5, 0.5, 1.0, 1.0]);
        t.drag_border(true, 0, 9.0);
        assert!((t.cols.iter().sum::<f32>() - 4.0).abs() < 1e-5 && t.cols[1] > 0.0);
        assert_eq!(t.cell_at(0.9, 0.9), (1, 3));
        assert_eq!(t.cell_at(0.1, 0.1), (0, 0));
    }
}
