// Copyright 2026 the Parley Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Inline space that isn't a glyph's own: the edges of spans (CSS margin, border and padding of
//! non-atomic inline boxes), the way to the next tab stop, and what rounds an advance.
//!
//! None is an item of the layout. An edge is a gap at the outer side of the span's first or
//! last character, so a line can't break between an edge and the content it belongs to. A tab's
//! advance depends on where on the line it is. The line breaker, the content widths and the
//! alignment (which writes the gaps used for painting) all take them from here.

use alloc::vec::Vec;
use core::range::Range;

use parley_engine::NormalizedCoord;
use parley_engine::shape::{ShapedCluster, Whitespace};
use skrifa::instance::{NormalizedCoord as SkrifaCoord, Size};
use skrifa::{FontRef, MetadataProvider};
use smallvec::SmallVec;

use crate::FontData;
use crate::layout::data::RunData;
use crate::layout::{Layout, LayoutData, Style};
use crate::style::Brush;

/// The space a span takes up beside its content, for [`Layout::set_span_edges`].
#[derive(Clone, Debug, PartialEq)]
pub struct SpanEdges<B> {
    /// The brush of the span's style. A span's edges enclose the text with this brush and that of
    /// the spans nested in it.
    pub brush: B,
    /// Space at the left end.
    pub left: f32,
    /// Space at the right end.
    pub right: f32,
    /// Byte offset of the span in the text. Used for a span without content only, whose space goes
    /// there.
    pub index: usize,
}

/// A span with [`SpanEdges`] that has content.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgedSpan<B> {
    /// The brush of the span's style.
    pub brush: B,
    /// Byte offset of the character that has the left edge.
    pub left: usize,
    /// Byte offset of the character that has the right edge.
    pub right: usize,
}

/// What `tab-size` is set to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TabSize {
    /// This many advances of the space character.
    Spaces(f32),
    /// A length, in layout units.
    Length(f32),
}

/// The edges at one character, before and after it in logical order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CharEdges {
    char: u32,
    pub(crate) start: f32,
    pub(crate) end: f32,
}

/// What a run needs to know to lay out its tabs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RunTabs {
    /// The space glyph, drawn in place of the tab's.
    pub(crate) glyph: u32,
    /// The advance of a space, including the run's spacing.
    space: f32,
    /// The style [`TabSize`] is taken from.
    style: u16,
}

impl RunTabs {
    pub(crate) fn new(
        font: &FontData,
        font_size: f32,
        coords: &[NormalizedCoord],
        spacing: f32,
        style: u16,
    ) -> Option<Self> {
        let font = FontRef::from_index(font.data.as_ref(), font.index).ok()?;
        let glyph = font.charmap().map(' ')?;
        let coords: SmallVec<[SkrifaCoord; 4]> = coords
            .iter()
            .map(|c| SkrifaCoord::from_bits(c.to_bits()))
            .collect();
        let metrics = font.glyph_metrics(Size::new(font_size), coords.as_slice());
        Some(Self {
            glyph: glyph.to_u32(),
            space: metrics.advance_width(glyph)? + spacing,
            style,
        })
    }

    /// The advance of a tab at `x` from the start edge of the block. As CSS Text asks for, a stop
    /// nearer than half a space is skipped.
    pub(crate) fn advance(self, x: f32, sizes: &[TabSize]) -> f32 {
        let size = sizes.get(usize::from(self.style));
        let stop = match size.copied().unwrap_or(TabSize::Spaces(8.)) {
            TabSize::Spaces(count) => count * self.space,
            TabSize::Length(length) => length,
        };
        if stop.is_nan() || stop <= 0. {
            return 0.;
        }
        let rest = x % stop;
        let distance = if rest < 0. { -rest } else { stop - rest };
        if distance < self.space / 2. {
            distance + stop
        } else {
            distance
        }
    }
}

pub(crate) fn is_tab(cluster: &ShapedCluster) -> bool {
    cluster.whitespace() == Whitespace::Tab
}

impl RunData {
    /// What to add to the advance of `cluster` for [`RunData::whole_advances`].
    #[inline(always)]
    pub(crate) fn rounding(&self, cluster: &ShapedCluster) -> f32 {
        if self.whole_advances {
            cluster.advance.round() - cluster.advance
        } else {
            0.
        }
    }
}

impl<B: Brush> LayoutData<B> {
    /// Whether any cluster needs more than its run's spacing.
    #[inline(always)]
    pub(crate) fn has_extra_space(&self) -> bool {
        !self.char_edges.is_empty() || self.has_tabs || self.has_whole_advances
    }

    /// The span edges at the characters `chars`, before and after them in logical order.
    #[inline(always)]
    pub(crate) fn edges_of(&self, chars: Range<u32>) -> (f32, f32) {
        if self.char_edges.is_empty() {
            return (0., 0.);
        }
        let first = self.char_edges.partition_point(|e| e.char < chars.start);
        self.char_edges[first..]
            .iter()
            .take_while(|e| e.char < chars.end)
            .fold((0., 0.), |(start, end), e| (start + e.start, end + e.end))
    }
}

impl<B: Brush> Layout<B> {
    /// Sets the space that spans take up beside their content, replacing the earlier ones.
    ///
    /// Only the first line a span is on has its start, and only the last its end. A margin box
    /// next to different text isn't kerned against it, if the text was built with shaping splits
    /// at the ends of the span.
    ///
    /// This must be called before [`Layout::break_all_lines`] or [`Layout::break_lines`], and
    /// before [`Layout::calculate_content_widths`]. It is reset when the layout is
    /// [cleared](Self::clear) or built into.
    pub fn set_span_edges(&mut self, spans: impl IntoIterator<Item = SpanEdges<B>>) {
        let data = &mut self.data;
        data.char_edges.clear();
        data.edged_spans.clear();
        let spans: Vec<SpanEdges<B>> = spans.into_iter().collect();
        if spans.is_empty() {
            return;
        }

        // The edged spans each style is inside of. Styles come after their parents.
        let mut enclosing: Vec<SmallVec<[usize; 2]>> = Vec::with_capacity(data.styles.len());
        for (index, Style { brush, parent, .. }) in data.styles.iter().enumerate() {
            let mut inside = match usize::from(*parent) {
                parent if parent < index => enclosing[parent].clone(),
                _ => SmallVec::new(),
            };
            for (span, edges) in spans.iter().enumerate() {
                if edges.brush == *brush && !inside.contains(&span) {
                    inside.push(span);
                }
            }
            enclosing.push(inside);
        }

        let characters = data.shaped_text.characters();
        let has_no_box = |char: usize| characters[char].whitespace == Whitespace::Newline;
        // The first and last character of each span
        let mut extents: Vec<Option<(usize, usize)>> = Vec::new();
        extents.resize(spans.len(), None);
        for (char, character) in characters.iter().enumerate() {
            if has_no_box(char) {
                continue;
            }
            for &span in &enclosing[usize::from(character.style_index)] {
                let extent = extents[span].get_or_insert((char, char));
                extent.1 = char;
            }
        }

        let runs = data.shaped_text.runs();
        let is_rtl = |char: usize| {
            let run = runs.partition_point(|run| run.range.char_range.end <= char);
            runs[run].bidi_level.is_rtl()
        };
        let mut edges = Vec::new();
        let mut push = |char: usize, start: f32, end: f32| {
            edges.push(CharEdges {
                char: char as u32,
                start,
                end,
            });
        };
        for (span, extent) in spans.iter().zip(extents) {
            let Some((first, last)) = extent else {
                let next =
                    characters.partition_point(|c| (c.text_byte_start as usize) < span.index);
                let space = span.left + span.right;
                if next < characters.len() && !has_no_box(next) {
                    push(next, space, 0.);
                } else if next > 0 && !has_no_box(next - 1) {
                    push(next - 1, 0., space);
                }
                continue;
            };
            // The first character is at the span's left end if the text there goes to the right.
            // A span with both directions goes in that of the paragraph.
            let first_is_right = match (is_rtl(first), is_rtl(last)) {
                (true, true) => true,
                (false, false) => false,
                _ => data.base_level.is_rtl(),
            };
            let (left, right) = if first_is_right {
                push(first, span.right, 0.);
                push(last, 0., span.left);
                (last, first)
            } else {
                push(first, span.left, 0.);
                push(last, 0., span.right);
                (first, last)
            };
            data.edged_spans.push(EdgedSpan {
                brush: span.brush.clone(),
                left: characters[left].text_byte_start as usize,
                right: characters[right].text_byte_start as usize,
            });
        }

        edges.sort_by_key(|e| e.char);
        edges.dedup_by(|next, kept| {
            let same = next.char == kept.char;
            if same {
                kept.start += next.start;
                kept.end += next.end;
            }
            same
        });
        edges.retain(|e| e.start != 0. || e.end != 0.);
        data.char_edges = edges;
    }

    /// Rounds the advances of text that isn't in the first available font of its style: emoji, and
    /// characters that font lacks. Browsers on Linux do so, and lines break elsewhere without it.
    ///
    /// The same as for [`Self::set_span_edges`] applies to when to call this, and it is reset at the
    /// same time.
    pub fn round_fallback_advances(&mut self) {
        let data = &mut self.data;
        for (run, shaped) in data.runs.iter_mut().zip(data.shaped_text.runs()) {
            let font = &data.shaped_text.fonts()[shaped.font_index].font;
            let first = shaped.shaped_clusters_range.start as usize;
            let style = data.shaped_text.shaped_clusters()[first].style_index;
            let first_font = data.style_metrics[usize::from(style)].first_font;
            run.whole_advances = first_font != Some((font.data.id(), font.index));
            data.has_whole_advances |= run.whole_advances;
        }
    }

    /// The spans with content among those given to [`Self::set_span_edges`], in that order.
    pub fn edged_spans(&self) -> &[EdgedSpan<B>] {
        &self.data.edged_spans
    }

    /// Whether the text has a tab, so that [`Self::set_tab_sizes`] makes a difference.
    pub fn has_tabs(&self) -> bool {
        self.data.has_tabs
    }

    /// Sets the distance of the tab stops for each span, given by its brush. It is 8 spaces
    /// otherwise.
    ///
    /// The same as for [`Self::set_span_edges`] applies to when to call this.
    pub fn set_tab_sizes(&mut self, mut size: impl FnMut(&B) -> TabSize) {
        self.data.tab_sizes.clear();
        self.data
            .tab_sizes
            .extend(self.data.styles.iter().map(|s| size(&s.brush)));
    }
}
