//! The boxes of non-atomic inline elements (e.g. `<span>`, `<code>`, `<a>`).
//!
//! These elements have no layout box of their own: they are spans of their inline root's text
//! layout. Their inline margin, border and padding are given to Parley as span edges, so that they
//! take up space on the line. The box itself has a fragment on each line, which is calculated from
//! the finished lines here.

use blitz_traits::node_id::NodeId;
use parley::layout::{SpanEdges, TabSize};
use parley::{Line, PositionedLayoutItem};
use smallvec::SmallVec;
use style::computed_values::direction::T as Direction;
use style::properties::ComputedValues;
use style::values::computed::{CSSPixelLength, LengthPercentage};
use style::values::generics::length::GenericLengthOrNumber;
use style::values::specified::box_::DisplayInside;
use stylo_taffy::CopyStyleGetters;
use taffy::Rect;

use crate::layout::quirks::border_width;
use crate::node::{TextBrush, TextLayout};
use crate::{Node, NodeTree};

/// A non-atomic inline element with a margin, border or padding.
#[derive(Clone, Copy)]
pub(crate) struct BoxedSpan {
    pub(crate) node_id: NodeId,
    /// Where the element is in the text. Used if it has no content.
    pub(crate) text_index: usize,
    /// Whether white space came right before the element.
    pub(crate) after_space: bool,
    /// Whether the element starts and ends here. A block inside it splits it into pieces, and only
    /// the first and last of them have these ends.
    pub(crate) starts: bool,
    pub(crate) ends: bool,
}

/// The part of a non-atomic inline element's box that is on one line, in CSS pixels.
///
/// The sides cut off by a line break have no border and padding (`box-decoration-break: slice`).
#[derive(Clone, Copy, Debug)]
pub struct InlineSpanFragment {
    pub node_id: NodeId,
    /// The border box, relative to the content box of the inline root.
    pub border_box: Rect<f32>,
    pub border: Rect<f32>,
    pub padding: Rect<f32>,
}

/// The sides of an inline element's box, in CSS pixels.
struct Sides {
    margin: Rect<f32>,
    border: Rect<f32>,
    padding: Rect<f32>,
}

impl Sides {
    fn clear_left(&mut self) {
        self.margin.left = 0.0;
        self.border.left = 0.0;
        self.padding.left = 0.0;
    }

    fn clear_right(&mut self) {
        self.margin.right = 0.0;
        self.border.right = 0.0;
        self.padding.right = 0.0;
    }

    /// Percentages resolve against `basis`, the width of the containing block. The vertical
    /// margins of inline elements do nothing and are left out.
    fn of(style: &ComputedValues, basis: f32) -> Self {
        let basis = CSSPixelLength::new(basis);
        let resolve = |length: &LengthPercentage| length.resolve(basis).px();
        let margin = style.get_margin();
        let [margin_left, margin_right] = [&margin.margin_left, &margin.margin_right].map(|m| {
            use style::values::computed::Margin;
            match m {
                Margin::LengthPercentage(length) => resolve(length),
                // `auto` is 0 for inline elements, and they can't be anchored
                _ => 0.0,
            }
        });
        let border = style.get_border();
        let padding = style.get_padding();
        Self {
            margin: Rect {
                left: margin_left,
                right: margin_right,
                top: 0.0,
                bottom: 0.0,
            },
            border: Rect {
                left: border_width(&border.border_left_width, border.border_left_style),
                right: border_width(&border.border_right_width, border.border_right_style),
                top: border_width(&border.border_top_width, border.border_top_style),
                bottom: border_width(&border.border_bottom_width, border.border_bottom_style),
            },
            padding: Rect {
                left: resolve(&padding.padding_left.0),
                right: resolve(&padding.padding_right.0),
                top: resolve(&padding.padding_top.0),
                bottom: resolve(&padding.padding_bottom.0),
            },
        }
    }
}

/// Whether the element has a margin, border or padding that can be other than zero.
pub(crate) fn has_box_sides(style: &ComputedValues) -> bool {
    // A percentage is not zero, whatever it resolves to
    let is_zero = |length: &LengthPercentage| length.to_length().is_some_and(|l| l.px() == 0.0);
    let is_zero_margin = |margin: &style::values::computed::Margin| {
        use style::values::computed::Margin;
        match margin {
            Margin::LengthPercentage(length) => is_zero(length),
            _ => true,
        }
    };
    let padding = style.get_padding();
    let margin = style.get_margin();
    let border = style.get_border();
    !(is_zero(&padding.padding_left.0)
        && is_zero(&padding.padding_right.0)
        && is_zero(&padding.padding_top.0)
        && is_zero(&padding.padding_bottom.0)
        && is_zero_margin(&margin.margin_left)
        && is_zero_margin(&margin.margin_right)
        && border.border_left_style.none_or_hidden()
        && border.border_right_style.none_or_hidden()
        && border.border_top_style.none_or_hidden()
        && border.border_bottom_style.none_or_hidden())
}

/// Whether the element has a margin, border or padding at its start (or end) that can be other than
/// zero.
pub(crate) fn has_inline_space(style: &ComputedValues, at_start: bool) -> bool {
    use style::values::computed::Margin;
    let is_zero = |length: &LengthPercentage| length.to_length().is_some_and(|l| l.px() == 0.0);
    let is_rtl = style.clone_direction() == Direction::Rtl;
    let (padding, margin, border) = (style.get_padding(), style.get_margin(), style.get_border());
    let (padding, margin, width, border_style) = if at_start != is_rtl {
        (
            &padding.padding_left,
            &margin.margin_left,
            &border.border_left_width,
            border.border_left_style,
        )
    } else {
        (
            &padding.padding_right,
            &margin.margin_right,
            &border.border_right_width,
            border.border_right_style,
        )
    };
    !is_zero(&padding.0)
        || matches!(margin, Margin::LengthPercentage(length) if !is_zero(length))
        || border_width(width, border_style) != 0.0
}

fn is_display_contents(node: &Node) -> bool {
    node.display_style()
        .is_some_and(|display| display.inside() == DisplayInside::Contents)
}

impl TextLayout {
    /// Sets the space at the ends of the inline elements, and the tab stops. Percentages resolve
    /// against `width`, the content width of the inline root.
    pub(crate) fn set_inline_spacing(&mut self, nodes: &NodeTree, width: f32) {
        self.spacing_width = width;
        let scale = self.layout.scale();
        if !self.boxed_spans.is_empty() {
            let edges = self.boxed_spans.iter().filter_map(|span| {
                let style = nodes.get(span.node_id)?.primary_styles()?;
                let mut sides = Sides::of(&style, width);
                let is_rtl = style.clone_direction() == Direction::Rtl;
                let (has_left, has_right) = if is_rtl {
                    (span.ends, span.starts)
                } else {
                    (span.starts, span.ends)
                };
                if !has_left {
                    sides.clear_left();
                }
                if !has_right {
                    sides.clear_right();
                }
                Some(SpanEdges {
                    brush: TextBrush { id: span.node_id },
                    left: (sides.margin.left + sides.border.left + sides.padding.left) * scale,
                    right: (sides.margin.right + sides.border.right + sides.padding.right) * scale,
                    index: span.text_index,
                })
            });
            self.layout.set_span_edges(edges);
        }
        if self.layout.has_tabs() {
            self.layout.set_tab_sizes(|brush| {
                let style = nodes.get(brush.id).and_then(|node| node.primary_styles());
                match style.map(|style| style.slow_clone_tab_size()) {
                    Some(GenericLengthOrNumber::Length(length)) => {
                        TabSize::Length(length.0.px() * scale)
                    }
                    Some(GenericLengthOrNumber::Number(count)) => TabSize::Spaces(count.0),
                    None => TabSize::Spaces(8.0),
                }
            });
        }
    }
}

/// An element with content on a line. Coordinates are in layout units.
struct LineSpan {
    node_id: NodeId,
    /// Index of the element enclosing this one, if it is an inline element too
    parent: Option<usize>,
    left: f32,
    right: f32,
    /// Its style in the Parley layout, if it has text directly inside it on this line.
    style_index: Option<u16>,
}

impl Node {
    /// The box fragments of all non-atomic inline elements in this inline root, line by line. On
    /// a line an element comes before those inside it.
    pub fn inline_span_fragments(&self) -> Vec<InlineSpanFragment> {
        let mut fragments = Vec::new();
        let Some(text_layout) = self
            .element_data()
            .and_then(|element| element.inline_layout_data.as_deref())
        else {
            return fragments;
        };
        let root_layout = self.unrounded_layout();
        let width = root_layout.content_box_width();
        let mut spans = SmallVec::new();
        for line in text_layout.layout.lines() {
            spans.clear();
            self.collect_line_spans(&line, &mut spans);
            self.push_line_fragments(text_layout, &line, &mut spans, width, &mut fragments);
        }
        fragments
    }

    fn collect_line_spans(&self, line: &Line<'_, TextBrush>, spans: &mut SmallVec<[LineSpan; 8]>) {
        let mut path: SmallVec<[NodeId; 8]> = SmallVec::new();
        for item in line.items() {
            let (innermost, left, right, style_index) = match &item {
                PositionedLayoutItem::GlyphRun(run) => {
                    let (left, right) = run.content_range();
                    (
                        Some(run.style().brush.id),
                        left,
                        right,
                        Some(run.style_index()),
                    )
                }
                PositionedLayoutItem::InlineBox(inline_box) => (
                    self.tree()
                        .get(NodeId::from_u64(inline_box.id))
                        .and_then(|node| node.parent),
                    inline_box.x,
                    inline_box.x + inline_box.width,
                    None,
                ),
            };

            // The inline elements around the item. One with `display: contents` has no box.
            path.clear();
            let mut next = innermost.filter(|id| *id != self.id);
            while let Some(node) = next.and_then(|id| self.tree().get(id)) {
                if node.is_non_atomic_inline() {
                    path.push(node.id);
                } else if !is_display_contents(node) {
                    break;
                }
                next = node.parent.filter(|id| *id != self.id);
            }

            let mut parent = None;
            for node_id in path.iter().rev() {
                let index = spans.iter().rposition(|span| span.node_id == *node_id);
                parent = Some(index.unwrap_or_else(|| {
                    spans.push(LineSpan {
                        node_id: *node_id,
                        parent,
                        left: f32::INFINITY,
                        right: f32::NEG_INFINITY,
                        style_index: None,
                    });
                    spans.len() - 1
                }));
            }
            if let Some(index) = parent {
                let span = &mut spans[index];
                span.left = span.left.min(left);
                span.right = span.right.max(right);
                if path.first().copied() == innermost {
                    span.style_index = span.style_index.or(style_index);
                }
            }
        }
    }

    fn push_line_fragments(
        &self,
        text_layout: &TextLayout,
        line: &Line<'_, TextBrush>,
        spans: &mut [LineSpan],
        width: f32,
        fragments: &mut Vec<InlineSpanFragment>,
    ) {
        let layout = &text_layout.layout;
        let scale = layout.scale();
        let on_line = |byte: usize| line.text_range().contains(&byte);
        let first = fragments.len();
        // From the inside out, as a box encloses the margin boxes of those in it
        for index in (0..spans.len()).rev() {
            let LineSpan {
                node_id,
                parent,
                left,
                right,
                style_index,
            } = spans[index];
            let Some(style) = self.tree().get(node_id).and_then(|n| n.primary_styles()) else {
                continue;
            };
            let mut sides = Sides::of(&style, width);
            let edges = layout.edged_spans().iter().find(|s| s.brush.id == node_id);
            let boxed = (text_layout.boxed_spans.iter()).find(|span| span.node_id == node_id);
            let is_rtl = style.clone_direction() == Direction::Rtl;
            let (has_left, has_right) = boxed.map_or((true, true), |span| {
                if is_rtl {
                    (span.ends, span.starts)
                } else {
                    (span.starts, span.ends)
                }
            });
            if !has_left || !edges.is_some_and(|edges| on_line(edges.left)) {
                sides.clear_left();
            }
            if !has_right || !edges.is_some_and(|edges| on_line(edges.right)) {
                sides.clear_right();
            }

            // The content area is as high as the element's own font, whatever is inside
            let style_index = style_index.or_else(|| {
                let index = layout.styles().iter().position(|s| s.brush.id == node_id)?;
                Some(index as u16)
            });
            let (baseline, metrics) = line.span_box(style_index.unwrap_or(0));
            let border_box = Rect {
                left: left / scale - sides.padding.left - sides.border.left,
                right: right / scale + sides.padding.right + sides.border.right,
                top: (baseline - metrics.ascent) / scale - sides.padding.top - sides.border.top,
                bottom: (baseline + metrics.descent) / scale
                    + sides.padding.bottom
                    + sides.border.bottom,
            };
            if let Some(parent) = parent {
                let parent = &mut spans[parent];
                parent.left = parent
                    .left
                    .min((border_box.left - sides.margin.left) * scale);
                parent.right = parent
                    .right
                    .max((border_box.right + sides.margin.right) * scale);
            }
            fragments.push(InlineSpanFragment {
                node_id,
                border_box,
                border: sides.border,
                padding: sides.padding,
            });
        }
        fragments[first..].reverse();
    }
}
