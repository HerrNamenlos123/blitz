use std::{
    ops::Range,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

use blitz_traits::node_id::NodeId;
use markup5ever::local_name;
use parley::{
    FloatedBox, FontContext, InlineBox, LayoutContext, LineBreakContext, WhiteSpaceCollapse,
};
use style::{
    computed_values::position::T as PositionProperty,
    values::{
        computed::{Display, Float, LengthPercentage},
        specified::box_::{DisplayInside, DisplayOutside},
    },
};
use stylo_taffy::CopyStyleGetters;

use crate::{
    NodeData, QuirksMode,
    layout::construct::needs_line,
    layout::inline::BoxedSpan,
    layout::inline::spans::has_box_sides,
    layout::list::BULLET_FONT_FAMILY,
    layout::quirks::border_width,
    layout::replaced::is_inline_box_element,
    node::{
        InlineLayoutBox, InlineLayoutBoxKind, ListItemLayout, ListItemLayoutPosition, Marker,
        NodeFlags, TextBrush, TextLayout,
    },
    text::parley::stylo_to_parley,
};
use parley_web::{CaseTransform, InlineBuilder, InlineBuilderScratch};

type Builder<'a> = InlineBuilder<'a, TextBrush>;

/// Which characters a line of text can break between, apart from the emergency breaks
#[derive(Clone, Copy, PartialEq, Eq)]
enum LineBreaks {
    /// Between words, as Chromium finds them
    Words,
    /// `word-break: break-all`, as in Chromium
    BreakAll,
    /// `line-break: anywhere`
    Anywhere,
}

impl LineBreaks {
    fn of(style: &parley::TextStyle<'_, '_, TextBrush>) -> Self {
        if matches!(style.line_break, parley::LineBreak::Anywhere) {
            Self::Anywhere
        } else if matches!(style.word_break, parley::WordBreak::BreakAll) {
            Self::BreakAll
        } else {
            Self::Words
        }
    }

    fn line_break_override(self) -> Option<&'static parley::LineBreakOverrideFn> {
        match self {
            Self::Words => Some(parley::CHROMIUM_LINE_BREAK_OVERRIDE),
            Self::BreakAll => Some(BREAK_ALL_OVERRIDE),
            Self::Anywhere => None,
        }
    }
}

static BREAK_ALL_OVERRIDE: &parley::LineBreakOverrideFn =
    &(break_all_override as fn(LineBreakContext) -> Option<bool>);

fn break_all_override(cx: LineBreakContext) -> Option<bool> {
    let LineBreakContext { before, after, .. } = cx;
    if before == ' ' && after != ' ' {
        return Some(true);
    }
    if !before.is_ascii() && before.is_alphanumeric() && matches!(after, '-' | '|') {
        return Some(true);
    }
    BREAK_ALL_TABLE.lookup(before, after)
}

/// Where a line can break between ASCII characters with `word-break: break-all`. It treats letters
/// and digits like ideographs, and other characters are still kept together with them.
static BREAK_ALL_TABLE: parley::AsciiLineBreakTable<9> = {
    const fn row(
        table: parley::AsciiLineBreakTableBuilder,
        before: &[u8],
        after: &[u8],
        allow: bool,
    ) -> parley::AsciiLineBreakTableBuilder {
        let mut table = table;
        let mut b = 0;
        while b < before.len() {
            let mut a = 0;
            while a < after.len() {
                let (before, after) = (before[b] as char, after[a] as char);
                table = table.with_pairs(before..=before, after..=after, allow);
                a += 1;
            }
            b += 1;
        }
        table
    }
    let table = parley::AsciiLineBreakTableBuilder::new()
        .with_pairs('!'..='~', '!'..='~', true)
        .with_pairs('!'..='~', '!'..='"', false)
        .with_pairs('!'..='~', '%'..='%', false)
        .with_pairs('!'..='~', '\''..='\'', false)
        .with_pairs('!'..='~', ')'..=')', false)
        .with_pairs('!'..='~', ','..=',', false)
        .with_pairs('!'..='~', '.'..='/', false)
        .with_pairs('!'..='~', ':'..=';', false)
        .with_pairs('!'..='~', '?'..='?', false)
        .with_pairs('!'..='~', ']'..=']', false)
        .with_pairs('!'..='~', '}'..='}', false)
        .with_pairs('"'..='"', '!'..='~', false)
        .with_pairs('$'..='$', '!'..='~', false)
        .with_pairs('\''..='(', '!'..='~', false)
        .with_pairs('['..='\\', '!'..='~', false)
        .with_pairs('{'..='{', '!'..='~', false);
    let table = row(table, b"!%?$-\\", b"%", true);
    let table = row(table, b"\"\\", b"(<[{", true);
    let table = row(table, b"-", b"\"'", true);
    let table = row(table, b",.:;-", b"$", false);
    let table = row(table, b",.:;", b"\\", false);
    table.build::<9>()
};

/// Collects how lines can break in each part of the text
#[derive(Default)]
struct LineBreakModeTracker {
    ranges: Vec<(Range<usize>, LineBreaks)>,
}

impl LineBreakModeTracker {
    fn record_range(&mut self, start: usize, end: usize, mode: LineBreaks) {
        if end > start {
            match self.ranges.last_mut() {
                Some((range, last)) if *last == mode => range.end = end,
                _ => self.ranges.push((start..end, mode)),
            }
        }
    }

    fn push_generated_text(
        &mut self,
        builder: &mut Builder<'_>,
        node_id: NodeId,
        text: &str,
        line_breaks: LineBreaks,
    ) {
        let start = builder.text().len();
        builder.push_generated_text(node_id.as_u64(), text);
        let end = builder.text().len();
        self.record_range(start, end, line_breaks);
    }

    fn push_text(
        &mut self,
        builder: &mut Builder<'_>,
        node_id: NodeId,
        text: &str,
        line_breaks: LineBreaks,
    ) {
        let start = builder.text().len();
        builder.push_text(node_id.as_u64(), text);
        let end = builder.text().len();
        self.record_range(start, end, line_breaks);
    }
}

/// The way lines can break for each pair of characters that a line break override is asked about:
/// the one of the second character
fn line_breaks_of_pairs(text: &str, ranges: &[(Range<usize>, LineBreaks)]) -> Vec<LineBreaks> {
    let mut pairs = Vec::new();
    let mut prev_is_mandatory = true;
    let mut ranges = ranges.iter().peekable();

    for (byte_pos, ch) in text.char_indices() {
        while ranges.next_if(|(range, _)| range.end <= byte_pos).is_some() {}
        let mode = ranges
            .peek()
            .filter(|(range, _)| range.contains(&byte_pos))
            .map_or(LineBreaks::Words, |(_, mode)| *mode);

        // UAX #14 mandatory line-break classes: LF, CR, BK (VT, FF, LS, PS), NL (NEL).
        let is_mandatory = matches!(
            ch,
            '\n' | '\r' | '\u{000B}' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
        );
        if !is_mandatory && !prev_is_mandatory {
            pairs.push(mode);
        }
        prev_is_mandatory = is_mandatory;
    }

    pairs
}

/// Whether the element's own line height counts on each line it has content on, also without text
/// directly inside it, despite the line height calculation quirk
/// (<https://quirks.spec.whatwg.org/#the-line-height-calculation-quirk>). As in Chrome, that is
/// so for list items and for inline boxes with a horizontal border or padding.
fn keeps_line_height(node: &crate::Node, is_root: bool) -> bool {
    let Some(style) = node.primary_styles() else {
        return false;
    };
    if is_root {
        return style.clone_display().is_list_item();
    }
    // A percentage is not zero, whatever it resolves to
    let is_zero = |length: &LengthPercentage| length.to_length().is_some_and(|l| l.px() == 0.0);
    let border = style.get_border();
    let padding = style.get_padding();
    border_width(&border.border_left_width, border.border_left_style) != 0.0
        || border_width(&border.border_right_width, border.border_right_style) != 0.0
        || !is_zero(&padding.padding_left.0)
        || !is_zero(&padding.padding_right.0)
}

pub(crate) fn build_inline_layout_into(
    nodes: &crate::NodeTree,
    layout_ctx: &mut LayoutContext<TextBrush>,
    font_ctx: &mut FontContext,
    inline_scratch: &mut InlineBuilderScratch,
    text_layout: &mut TextLayout,
    quirks_mode: QuirksMode,
    scale: f32,
    inline_context_root_node_id: NodeId,
) {
    // Get the inline context's root node's text styles
    let root_node = &nodes[inline_context_root_node_id];
    let root_node_style = root_node.primary_styles().or_else(|| {
        root_node
            .parent
            .and_then(|parent_id| nodes[parent_id].primary_styles())
    });

    let parley_style = root_node_style
        .as_ref()
        .map(|s| stylo_to_parley::style(inline_context_root_node_id, s))
        .unwrap_or_else(|| parley::TextStyle {
            white_space_collapse: WhiteSpaceCollapse::Collapse,
            ..Default::default()
        });
    let root_line_breaks = LineBreaks::of(&parley_style);

    // State only materialized when an inline formatting context mixes normal
    // Chromium ASCII line breaking with `word-break: break-all` or `line-break: anywhere` spans.
    let mixed_override_fn: OnceLock<Box<parley::LineBreakOverrideFn>> = OnceLock::new();

    let text_transform = root_node_style
        .as_deref()
        .map(|s| stylo_to_parley::case_transform(s))
        .unwrap_or(CaseTransform::NONE);

    let runs = layout_ctx.style_run_builder(font_ctx, scale, true);
    let mut builder = InlineBuilder::new(
        runs,
        inline_scratch,
        parley_style,
        text_transform,
        std::mem::take(&mut text_layout.text),
    );
    if let Some(style) = root_node_style.as_deref() {
        builder.set_base_direction(stylo_to_parley::base_direction(
            style.clone_direction(),
            style.clone_unicode_bidi(),
        ));
    }

    let mut line_break_tracker = LineBreakModeTracker::default();

    // Render position-inside list items
    if let Some(ListItemLayout {
        marker,
        position: ListItemLayoutPosition::Inside,
        ..
    }) = root_node
        .element_data()
        .and_then(|el| el.list_item_data.as_deref())
    {
        match marker {
            // Bullet glyphs live in the bundled bullet font. The position-outside
            // path already asks for it; without the same span here a marker like
            // disclosure-closed (U+25B8) falls back to the element's own font and
            // renders as a missing glyph.
            Marker::Char(char @ ('•' | '◦' | '▪')) => line_break_tracker.push_generated_text(
                // Every text font has these, and one with other metrics could make the line taller.
                &mut builder,
                inline_context_root_node_id,
                &format!("{char} "),
                root_line_breaks,
            ),
            Marker::Char(char) => {
                builder.push_modified_span(
                    [parley::StyleProperty::FontFamily(BULLET_FONT_FAMILY.into())],
                    CaseTransform::NONE,
                );
                line_break_tracker.push_generated_text(
                    &mut builder,
                    inline_context_root_node_id,
                    &format!("{char} "),
                    root_line_breaks,
                );
                builder.pop_span();
            }
            Marker::String(str) => line_break_tracker.push_generated_text(
                &mut builder,
                inline_context_root_node_id,
                str,
                root_line_breaks,
            ),
        }
    };
    // The marker is a separate box, so words in the content don't continue from it.
    builder.push_word_boundary();
    let boxes = &mut text_layout.boxes;
    boxes.clear();
    let boxed_spans = &mut text_layout.boxed_spans;
    boxed_spans.clear();

    // A piece of an inline element that is split by blocks is inside the element, and inside the ones
    // around it that are split too. Outermost first.
    let mut owners = Vec::new();
    let mut starts = root_node.flags.contains(NodeFlags::HAS_SPLIT_START);
    let mut ends = root_node.flags.contains(NodeFlags::HAS_SPLIT_END);
    let mut owner = root_node.split_inline_owner();
    while let Some(node) = owner {
        owners.push((node, starts, ends));
        owner = (node.parent)
            .map(|id| &nodes[id])
            .filter(|parent| parent.is_split_inline());
        if let Some(parent) = owner {
            starts &= parent.is_outermost_flow_child(node.id, true);
            ends &= parent.is_outermost_flow_child(node.id, false);
        }
    }
    let mut line_breaks = root_line_breaks;
    for (node, starts, ends) in owners.iter().rev() {
        let Some(style) = node.primary_styles() else {
            continue;
        };
        if has_box_sides(&style) {
            builder.push_shaping_split();
            boxed_spans.push(BoxedSpan {
                node_id: node.id,
                text_index: builder.text().len(),
                after_space: false,
                starts: *starts,
                ends: *ends,
            });
        }
        let text_transform = stylo_to_parley::case_transform(&style);
        let style = stylo_to_parley::style(node.id, &style);
        line_breaks = LineBreaks::of(&style);
        builder.push_span(style, text_transform);
    }
    build_inline_children(
        &mut builder,
        boxes,
        boxed_spans,
        &mut line_break_tracker,
        nodes,
        root_node,
        false,
        line_breaks,
    );
    if boxes.is_empty() && builder.text().is_empty() && needs_line(root_node) {
        // Something without a width, so that there is a line
        builder.push_generated_text(inline_context_root_node_id.as_u64(), "\u{200b}");
    }
    for _ in &owners {
        builder.pop_span();
    }

    match line_break_tracker.ranges.as_slice() {
        [] => builder.set_line_break_override(LineBreaks::Words.line_break_override()),
        [(_, line_breaks)] => {
            builder.set_line_break_override(line_breaks.line_break_override());
        }
        ranges => {
            let pairs = line_breaks_of_pairs(builder.text(), ranges);
            let cursor = AtomicUsize::new(0);
            let override_fn = mixed_override_fn.get_or_init(|| {
                Box::new(move |cx: LineBreakContext| -> Option<bool> {
                    let idx = cursor.fetch_add(1, Ordering::Relaxed);
                    let line_breaks = pairs.get(idx).copied().unwrap_or(LineBreaks::Words);
                    line_breaks.line_break_override()?(cx)
                })
            });
            builder.set_line_break_override(Some(&**override_fn));
        }
    }

    let (text, offset_map) = builder.build_into(&mut text_layout.layout);
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    text_layout.layout.round_fallback_advances();
    text_layout.text = text;
    text_layout.offset_map = offset_map;
    for span in &mut text_layout.boxed_spans {
        // A space before the element was only added with the content after it
        let next = text_layout.text[span.text_index..].chars().next();
        if span.after_space && next.is_some_and(|c| matches!(c, ' ' | '\u{3000}')) {
            span.text_index += next.map_or(0, char::len_utf8);
        }
    }

    if quirks_mode != QuirksMode::NoQuirks {
        text_layout.layout.set_line_height_quirk(|brush| {
            nodes.get(brush.id).is_some_and(|node| {
                keeps_line_height(node, brush.id == inline_context_root_node_id)
            })
        });
    }
    return;

    fn build_inline_children(
        builder: &mut Builder,
        boxes: &mut Vec<InlineLayoutBox>,
        boxed_spans: &mut Vec<BoxedSpan>,
        line_break_tracker: &mut LineBreakModeTracker,
        nodes: &crate::NodeTree,
        node: &crate::Node,
        use_layout_children: bool,
        parent_line_breaks: LineBreaks,
    ) {
        if let Some(before_id) = node.before() {
            build_inline_layout_recursive(
                builder,
                boxes,
                boxed_spans,
                line_break_tracker,
                nodes,
                before_id,
                parent_line_breaks,
            );
        }
        // Use the layout children (not the DOM children) so that table parts wrapped in an
        // anonymous inline-table are laid out inside the wrapper. Not for the root: its
        // layout children are the embedded-box list, not its inline content.
        let children = match node.layout_children.borrow().as_deref() {
            Some(wrapped) if use_layout_children => wrapped.to_vec(),
            _ => node.children.to_vec(),
        };
        for child_id in children {
            build_inline_layout_recursive(
                builder,
                boxes,
                boxed_spans,
                line_break_tracker,
                nodes,
                child_id,
                parent_line_breaks,
            );
        }
        if let Some(after_id) = node.after() {
            build_inline_layout_recursive(
                builder,
                boxes,
                boxed_spans,
                line_break_tracker,
                nodes,
                after_id,
                parent_line_breaks,
            );
        }
    }

    fn build_inline_layout_recursive(
        builder: &mut Builder,
        boxes: &mut Vec<InlineLayoutBox>,
        boxed_spans: &mut Vec<BoxedSpan>,
        line_break_tracker: &mut LineBreakModeTracker,
        nodes: &crate::NodeTree,
        node_id: NodeId,
        parent_line_breaks: LineBreaks,
    ) {
        let node = &nodes[node_id];

        let style = node.primary_styles();
        let style = style.as_ref();

        let text_transform = style
            .map(|s| stylo_to_parley::case_transform(s))
            .unwrap_or(CaseTransform::NONE);

        match &node.data {
            NodeData::Element(element_data) | NodeData::AnonymousBlock(element_data) => {
                // if the input type is hidden, hide it
                if *element_data.name.local == *"input" {
                    if let Some("hidden") = element_data.attr(local_name!("type")) {
                        return;
                    }
                }

                let display = node.display_style().unwrap_or(Display::inline());
                let tag_name = &element_data.name.local;
                match (display.outside(), display.inside()) {
                    (DisplayOutside::None, DisplayInside::None) => {}
                    (DisplayOutside::None, DisplayInside::Contents) => {
                        let properties = style.map(|s| {
                            [
                                parley::StyleProperty::WhiteSpaceCollapse(
                                    stylo_to_parley::white_space_collapse(
                                        s.clone_white_space_collapse(),
                                    ),
                                ),
                                parley::StyleProperty::TextWrapMode(
                                    stylo_to_parley::text_wrap_mode(s.clone_text_wrap_mode()),
                                ),
                                parley::StyleProperty::CollapsedSpace(
                                    stylo_to_parley::collapsed_space(s.clone_text_transform()),
                                ),
                            ]
                        });
                        builder
                            .push_modified_span(properties.into_iter().flatten(), text_transform);
                        build_inline_children(
                            builder,
                            boxes,
                            boxed_spans,
                            line_break_tracker,
                            nodes,
                            node,
                            true,
                            parent_line_breaks,
                        );
                        builder.pop_span();
                    }
                    (DisplayOutside::Inline, DisplayInside::Flow)
                        if !is_inline_box_element(tag_name) =>
                    {
                        if *tag_name == local_name!("br") {
                            // TODO: update span id for br spans
                            builder.push_line_break(node_id.as_u64());
                            return;
                        }

                        let is_boxed = style.is_some_and(|s| has_box_sides(s));
                        if is_boxed {
                            // Text in the box isn't kerned against the text outside
                            builder.push_shaping_split();
                            let text = builder.text();
                            boxed_spans.push(BoxedSpan {
                                node_id,
                                text_index: text.len(),
                                after_space: builder.has_pending_whitespace(),
                                starts: true,
                                ends: true,
                            });
                        }
                        if node.before().is_some()
                            || !node.children.is_empty()
                            || node.after().is_some()
                        {
                            let style = style
                                .map(|s| stylo_to_parley::style(node.id, s))
                                .unwrap_or_else(|| parley::TextStyle {
                                    white_space_collapse: WhiteSpaceCollapse::Collapse,
                                    ..Default::default()
                                });
                            let span_line_breaks = LineBreaks::of(&style);
                            builder.push_span(style, text_transform);
                            build_inline_children(
                                builder,
                                boxes,
                                boxed_spans,
                                line_break_tracker,
                                nodes,
                                node,
                                true,
                                span_line_breaks,
                            );
                            builder.pop_span();
                        }
                        if is_boxed {
                            builder.push_shaping_split();
                        }
                    }
                    (_, _) => {
                        let id = node_id.as_u64();
                        let position = style
                            .map(|s| s.clone_position())
                            .unwrap_or(PositionProperty::Static);
                        let float = style.map(|s| s.clone_float()).unwrap_or(Float::None);
                        let (kind, text_index) = if position.is_absolutely_positioned() {
                            (
                                InlineLayoutBoxKind::Absolute,
                                builder.push_out_of_flow_box(id),
                            )
                        } else if cfg!(feature = "floats") && float.is_floating() {
                            let floated_box = FloatedBox { id, index: 0 };
                            (
                                InlineLayoutBoxKind::Floated,
                                builder.push_floated_box(id, floated_box),
                            )
                        } else {
                            let inline_box = InlineBox {
                                id,
                                index: 0,
                                width: 0.0,
                                height: 0.0,
                                baseline: None,
                                vertical_align: style
                                    .map(|s| stylo_to_parley::vertical_align(s))
                                    .unwrap_or_default(),
                            };
                            (
                                InlineLayoutBoxKind::Inline,
                                builder.push_inline_box(id, inline_box),
                            )
                        };
                        boxes.push(InlineLayoutBox {
                            node_id,
                            text_index,
                            kind,
                        });
                    }
                };
            }
            NodeData::Text(data) => {
                line_break_tracker.push_text(builder, node_id, &data.content, parent_line_breaks)
            }
            NodeData::Comment { .. } => {
                // node.remove_damage(CONSTRUCT_DESCENDENT | CONSTRUCT_FC | CONSTRUCT_BOX);
            }
            NodeData::Document(_) => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use blitz_traits::shell::{ColorScheme, Viewport};

    use crate::{Attribute, BaseDocument, DocumentConfig, NodeId, node::TextLayout, qual_name};

    fn style_attr(value: &str) -> Attribute {
        Attribute {
            name: qual_name!("style"),
            value: value.to_string(),
        }
    }

    fn make_inline_doc(container_style: &str, text_content: &str) -> (BaseDocument, NodeId) {
        let config = DocumentConfig {
            viewport: Some(Viewport::new(800, 600, 1.0, ColorScheme::Light)),
            ..Default::default()
        };
        make_inline_doc_with(config, container_style, text_content)
    }

    fn make_inline_doc_with(
        config: DocumentConfig,
        container_style: &str,
        text_content: &str,
    ) -> (BaseDocument, NodeId) {
        let mut doc = BaseDocument::new(config);
        let root_id = doc.root_node().id;

        let mut mutator = doc.mutate();
        let html = mutator.create_element(qual_name!("html"), vec![style_attr("display:block")]);
        let body = mutator.create_element(
            qual_name!("body"),
            vec![style_attr("display:block;margin:0")],
        );
        let container = mutator.create_element(
            qual_name!("div"),
            vec![style_attr(&format!("display:block;{container_style}"))],
        );
        let text = mutator.create_text_node(text_content);
        mutator.append_children(container, &[text]);
        mutator.append_children(body, &[container]);
        mutator.append_children(html, &[body]);
        mutator.append_children(root_id, &[html]);
        drop(mutator);

        doc.resolve_at_time_origin();
        (doc, container)
    }

    fn inline_layout(doc: &BaseDocument, container: NodeId) -> &TextLayout {
        doc.nodes[container]
            .element_data()
            .unwrap()
            .inline_layout_data
            .as_deref()
            .unwrap()
    }

    #[test]
    fn default_overflow_wrap_does_not_break_ascii_slash_or_pipe_tokens() {
        for token in [
            "https://example.com/path/segment",
            "10:playground|16:tooltip",
        ] {
            for width_px in [60, 184] {
                let css = format!("width:{width_px}px;font-family:monospace;font-size:16px");
                let (doc, container) = make_inline_doc(&css, token);
                let text_layout = inline_layout(&doc, container);
                let widths = text_layout.layout.calculate_content_widths();
                if widths.max == 0.0 {
                    eprintln!("skipping: no usable font (text measures 0x0)");
                    return;
                }

                assert!(
                    widths.max > width_px as f32,
                    "expected {token:?} max-content width ({}) to exceed {width_px}px",
                    widths.max
                );
                assert!(
                    (widths.min - widths.max).abs() < 0.01,
                    "expected min-content width ({}) to match max-content width ({}) for {token:?}",
                    widths.min,
                    widths.max
                );
                assert_eq!(
                    text_layout.layout.len(),
                    1,
                    "expected {token:?} not to soft-wrap under default overflow-wrap: normal at {width_px}px"
                );
            }
        }
    }

    #[test]
    fn overflow_wrap_anywhere_and_word_break_break_all_wrap_ascii_slash_and_pipe_tokens() {
        for token in [
            "https://example.com/path/segment",
            "10:playground|16:tooltip",
        ] {
            for rule in ["overflow-wrap:anywhere", "word-break:break-all"] {
                let css = format!("width:184px;font-family:monospace;font-size:16px;{rule}");
                let (doc, container) = make_inline_doc(&css, token);
                let text_layout = inline_layout(&doc, container);
                let widths = text_layout.layout.calculate_content_widths();
                if widths.max == 0.0 {
                    eprintln!("skipping: no usable font (text measures 0x0)");
                    return;
                }

                assert!(
                    widths.max > 184.0,
                    "expected {token:?} max-content width ({}) to exceed 184px",
                    widths.max
                );
                assert!(
                    widths.min < 184.0,
                    "expected {token:?} min-content width ({}) under {rule} to be < 184px",
                    widths.min
                );
                assert!(
                    text_layout.layout.len() >= 2,
                    "expected {token:?} under {rule} to wrap across multiple lines inside 184px"
                );
                for line in text_layout.layout.lines() {
                    let visible_advance = line.metrics().advance - line.metrics().hanging_advance;
                    assert!(
                        visible_advance <= 184.5,
                        "expected wrapped line advance ({visible_advance}) <= 184px under {rule}"
                    );
                }
            }
        }
    }

    #[test]
    fn space_delimited_words_soft_wrap_normally() {
        let text = "alpha beta gamma delta epsilon";
        let css = "width:184px;font-family:monospace;font-size:16px";
        let (doc, container) = make_inline_doc(css, text);
        let text_layout = inline_layout(&doc, container);
        let widths = text_layout.layout.calculate_content_widths();
        if widths.max == 0.0 {
            eprintln!("skipping: no usable font (text measures 0x0)");
            return;
        }

        assert!(
            widths.max > 184.0,
            "expected {text:?} max-content width ({}) to exceed 184px",
            widths.max
        );
        assert!(
            widths.min < 184.0,
            "expected {text:?} min-content width ({}) to be < 184px",
            widths.min
        );
        assert!(
            text_layout.layout.len() >= 2,
            "expected space-delimited words to soft-wrap inside 184px"
        );
        for line in text_layout.layout.lines() {
            let visible_advance = line.metrics().advance - line.metrics().hanging_advance;
            assert!(
                visible_advance <= 184.5,
                "expected wrapped line advance ({visible_advance}) <= 184px"
            );
        }
    }

    #[test]
    fn mixed_normal_and_unrestricted_spans_preserve_per_span_breaking() {
        for span_rule in ["word-break:break-all", "line-break:anywhere"] {
            let mut doc = BaseDocument::new(DocumentConfig {
                viewport: Some(Viewport::new(800, 600, 1.0, ColorScheme::Light)),
                ..Default::default()
            });
            let root_id = doc.root_node().id;

            let mut mutator = doc.mutate();
            let html =
                mutator.create_element(qual_name!("html"), vec![style_attr("display:block")]);
            let body = mutator.create_element(
                qual_name!("body"),
                vec![style_attr("display:block;margin:0")],
            );
            let container = mutator.create_element(
                qual_name!("div"),
                vec![style_attr(
                    "display:block;width:80px;font-family:monospace;font-size:16px",
                )],
            );
            let normal_slash = mutator.create_text_node("ab/cd ");
            let span = mutator.create_element(qual_name!("span"), vec![style_attr(span_rule)]);
            let span_text = mutator.create_text_node("10:playground|16:tooltip");
            mutator.append_children(span, &[span_text]);
            mutator.append_children(container, &[normal_slash, span]);
            mutator.append_children(body, &[container]);
            mutator.append_children(html, &[body]);
            mutator.append_children(root_id, &[html]);
            drop(mutator);

            doc.resolve_at_time_origin();

            let text_layout = inline_layout(&doc, container);
            let widths = text_layout.layout.calculate_content_widths();
            if widths.max == 0.0 {
                eprintln!("skipping: no usable font (text measures 0x0)");
                return;
            }

            let lines: Vec<&str> = text_layout
                .layout
                .lines()
                .map(|line| &text_layout.text[line.text_range()])
                .collect();
            assert!(
                lines[0].starts_with("ab/cd"),
                "expected normal prefix \"ab/cd\" to stay unbroken on first line, got {lines:?}"
            );
            assert!(
                lines.len() >= 3,
                "expected {span_rule} span to wrap across multiple lines in 80px, got {lines:?}"
            );
        }
    }

    #[test]
    fn emoji_use_the_emoji_font_before_the_fonts_of_the_text() {
        use parley::fontique::{
            Blob, Collection, CollectionOptions, FontInfoOverride, GenericFamily, SourceCache,
        };
        use std::sync::Arc;

        // Two fonts with a glyph for U+25AA, one for emoji
        let mut font_ctx = parley::FontContext {
            source_cache: SourceCache::new_shared(),
            collection: Collection::new(CollectionOptions {
                shared: false,
                system_fonts: false,
            }),
        };
        let [text_font, emoji_font] = [
            (GenericFamily::SansSerif, "Text"),
            (GenericFamily::Emoji, "Emoji"),
        ]
        .map(|(generic, name)| {
            let blob = Blob::new(Arc::new(crate::BULLET_FONT) as _);
            let id = blob.id();
            let info = FontInfoOverride {
                family_name: Some(name),
                ..Default::default()
            };
            let families = font_ctx.collection.register_fonts(blob, Some(info));
            font_ctx
                .collection
                .set_generic_families(generic, families.iter().map(|(id, _)| *id));
            id
        });

        for (text, expected) in [("\u{25aa}\u{fe0f}", emoji_font), ("\u{25aa}", text_font)] {
            let config = DocumentConfig {
                viewport: Some(Viewport::new(800, 600, 1.0, ColorScheme::Light)),
                font_ctx: Some(font_ctx.clone()),
                ..Default::default()
            };
            let (doc, container) = make_inline_doc_with(config, "font-family:sans-serif", text);
            let layout = &inline_layout(&doc, container).layout;
            let line = layout.lines().next().unwrap();
            let fonts: Vec<u64> = line.runs().map(|run| run.font().data.id()).collect();
            assert_eq!(fonts, [expected], "{text:?}");
        }
    }
}
