//! Which predicted glyphs fit on the cursor row, and the span of cells the
//! overlay covers to draw them. Pure cell arithmetic: the host supplies the
//! grid geometry and turns cells into points.

use crate::glyph::{PredictedGlyph, Standing};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PredictionOverlayLayout {
    /// The glyphs to draw, each keeping its offset from the live cursor.
    pub glyphs: Vec<PredictedGlyph>,
    /// Offset from the cursor of the overlay's first cell. Negative while a
    /// confirmed glyph is held, positive when the first drawn glyph follows
    /// keystrokes that were never shown.
    pub leading_offset: i32,
    /// Offset of the caret marking where typing continues, or `None` when that
    /// cell is past the right margin.
    pub caret_offset: Option<i32>,
    /// Cells from `leading_offset` through the last glyph or the caret.
    pub cell_count: i32,
}

impl PredictionOverlayLayout {
    /// `cursor_column`: the cursor's zero-based column on screen; `columns`:
    /// the grid's width. `None` when nothing should be drawn.
    pub fn new(glyphs: &[PredictedGlyph], cursor_column: i32, columns: i32) -> Option<Self> {
        // On the last column the cursor may be waiting to wrap, and nothing
        // says whether the character under it is already printed. Offsets
        // there could be off by one cell either way, so prediction stops at the
        // margin rather than guess.
        if columns <= 0 || cursor_column < 0 || cursor_column >= columns.saturating_sub(1) {
            return None;
        }
        // Single-pass scan: filter glyphs that fit on the cursor row while tracking
        // row bounds, last live glyph, minimum offset, and speculative presence.
        let mut on_row = Vec::with_capacity(glyphs.len());
        let mut first_on_row: Option<i32> = None;
        let mut last_on_row: Option<i32> = None;
        let mut last_typed: Option<i32> = None;
        let mut min_all: Option<i32> = None;
        let mut has_speculative = false;
        for &glyph in glyphs {
            if cursor_column
                .checked_add(glyph.offset)
                .is_some_and(|col| (0..columns).contains(&col))
            {
                on_row.push(glyph);
                first_on_row = Some(first_on_row.map_or(glyph.offset, |v| v.min(glyph.offset)));
                last_on_row = Some(last_on_row.map_or(glyph.offset, |v| v.max(glyph.offset)));
            }
            if glyph.standing != Standing::Erased {
                last_typed = Some(last_typed.map_or(glyph.offset, |v| v.max(glyph.offset)));
            }
            if glyph.standing == Standing::Speculative {
                has_speculative = true;
            }
            min_all = Some(min_all.map_or(glyph.offset, |v| v.min(glyph.offset)));
        }
        let (Some(first), Some(last)) = (first_on_row, last_on_row) else {
            return None;
        };
        // Typing continues after the last live glyph, or, when every drawn cell
        // is a deleted one, at the first of those.
        let caret = match last_typed {
            Some(offset) => offset.saturating_add(1),
            None => min_all?,
        };
        // Left of the cursor with nothing speculative, the caret would mark where
        // typing resumes once a pending erase lands, beside the live cursor
        // ghostty already draws. Only a drawn prediction justifies a second one.
        let caret_is_ahead = caret >= 0 || has_speculative;
        let caret_offset = (caret_is_ahead
            && cursor_column.checked_add(caret).is_some_and(|col| col < columns))
        .then_some(caret);
        Some(Self {
            glyphs: on_row,
            leading_offset: first,
            caret_offset,
            cell_count: last
                .max(caret_offset.unwrap_or(last))
                .saturating_sub(first)
                .saturating_add(1),
        })
    }
}
