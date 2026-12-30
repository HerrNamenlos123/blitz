//! The quirks-mode rules for the root and the body of a quirks-mode document.
//!
//! In quirks mode the `html` element fills the viewport and the `body` element fills the
//! `html` element (the quirks standard, §3.6 and §3.7). Both rules are about the *used*
//! height of a box, and a used height is not something a stylesheet can say: the rule is a
//! border box of the viewport's height less the box's own margins, and no `height` or
//! `min-height` declaration can say that. The layout applies the rules here instead, as a
//! minimum height on the two boxes.
//!
//! A minimum is what the rules come to: they take the larger of the viewport's height and the
//! height the box would have anyway, so a document whose content is taller than the viewport
//! still grows with its content, and one whose content is shorter has the viewport's height.
//!
//! A percentage height on a box in the body also has a meaning it lacks in CSS: where the
//! containing block's height is `auto`, it resolves against the next ancestor whose height is
//! known, in the end the body (§3.5). See [`LayoutPassState::quirks_percent_height`].
//!
//! The default margins of paragraphs, headings and lists are ignored at the start of the body and
//! of a table cell, and those of a paragraph at the end of a cell as well. The standard says so for
//! the direct children (<https://html.spec.whatwg.org/multipage/rendering.html#margin-collapsing-quirks>);
//! Chromium, which this follows, ignores them wherever they collapse up to that edge, also through
//! the `div`s in between. So the layout decides it: see [`LayoutPassState::quirky_margins`].
//!
//! The rules are written in terms of the block axis, which for a horizontal writing mode is
//! the vertical one. A document with a vertical writing mode is laid out with the rules for
//! its horizontal axis, which the rules do not ask for.

use markup5ever::local_name;
use style::properties::generated::longhands::box_sizing::computed_value::T as BoxSizing;
use style::properties::{ComputedValues, LonghandId, PropertyDeclarationId};
use style::rule_tree::CascadeOrigin;
use style::shared_lock::SharedRwLockReadGuard;
use style::values::computed::length_percentage::Unpacked;
use style::values::computed::{BorderSideWidth, LengthPercentage};
use style::values::generics::NonNegative;
use style::values::generics::length::{GenericMargin, GenericSize};
use style::values::specified::border::BorderStyle;
use style::values::specified::box_::{Display, DisplayInside, DisplayOutside};

use blitz_traits::node_id::NodeId;
#[cfg(feature = "floats")]
use stylo_taffy::CopyStyleGetters;

use crate::document::BaseDocument;
use crate::layout::LayoutPassState;
use crate::node::Node;
use crate::quirks::QuirksMode;

/// A margin value: a length, a percentage, `auto`, or one of the anchor-sizing functions.
type MarginVal = GenericMargin<LengthPercentage>;
/// A `height` or `width` value.
type Size = GenericSize<NonNegative<LengthPercentage>>;

/// The minimum heights the quirks-mode rules give the root and the body of a document.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Floors {
    /// The document element and the minimum height the rules give it, in the terms of the box's
    /// own `box-sizing`.
    pub(crate) root: Option<(NodeId, f32)>,
    /// The body element and the minimum height the rules give it, in the terms of the box's own
    /// `box-sizing`.
    pub(crate) body: Option<(NodeId, f32)>,
    /// The body element and the height its content box has, before its content makes it
    /// taller. Percentage heights inside the body resolve against it (§3.5).
    pub(crate) body_content: Option<(NodeId, f32)>,
}

/// The measurements the rules need from a box.
struct Edges {
    /// The used margins on the block axis, top and bottom together.
    block_margin: f32,
    /// The used padding and border on the block axis, top and bottom together.
    block_padding_border: f32,
    /// The used margins on the inline axis, left and right together.
    inline_margin: f32,
    /// The used padding and border on the inline axis, left and right together.
    inline_padding_border: f32,
    /// Whether the box's height is its border box rather than its content box.
    border_box: bool,
    /// The box's own `min-height`, in the terms of its `box-sizing`.
    min_height: Option<f32>,
}

/// The floors for a document, from the mode it is in.
pub(crate) fn floors_for(doc: &BaseDocument) -> Floors {
    let root = doc.try_root_element();
    let body = root.and_then(|root| body_of(doc, root));
    let viewport = doc.stylist.device().au_viewport_size();
    Floors::for_document(
        doc.quirks_mode(),
        root,
        body,
        (viewport.width.to_f32_px(), viewport.height.to_f32_px()),
    )
}

/// The document's body element, if it has one.
fn body_of<'doc>(doc: &'doc BaseDocument, root: &Node) -> Option<&'doc Node> {
    root.children.iter().find_map(|id| {
        let node = doc.get_node(*id)?;
        node.data
            .downcast_element()
            .is_some_and(|element| element.name.local == local_name!("body"))
            .then_some(node)
    })
}

impl Floors {
    /// The floors for a document in `mode`.
    ///
    /// `root` is the document element and `body` the document's body element; `viewport` is
    /// the size of the initial containing block in CSS pixels.
    pub(crate) fn for_document(
        mode: QuirksMode,
        root: Option<&Node>,
        body: Option<&Node>,
        viewport: (f32, f32),
    ) -> Floors {
        let mut floors = Floors::default();
        // The rules apply to quirks-mode documents only: a limited-quirks document is laid out
        // by the CSS rules alone.
        if mode != QuirksMode::Quirks {
            return floors;
        }
        let (width, height) = viewport;
        let Some(root) = root else {
            return floors;
        };
        let Some(root_style) = root.primary_styles() else {
            return floors;
        };
        let Some(root_edges) = edges(&root_style, width, height) else {
            return floors;
        };

        // The root element fills the viewport: its border box is the viewport's height less its
        // own margins (§3.6). With a height of its own it is laid out by the CSS rules alone.
        let root_content_box = if height_is_auto(&root_style) {
            let root_border_box = height - root_edges.block_margin;
            let root_content_box = root_border_box - root_edges.block_padding_border;
            floors.root = Some((
                root.id,
                minimum(
                    root_border_box,
                    root_content_box,
                    root_edges.border_box,
                    root_edges.min_height,
                ),
            ));
            root_content_box
        } else if let Some(height) = content_height(&root_style, &root_edges, height) {
            height
        } else {
            return floors;
        };

        let Some(body) = body else {
            return floors;
        };
        let Some(body_style) = body.primary_styles() else {
            return floors;
        };
        // The body's margins and padding resolve against the html element's content width.
        let containing_width = width - root_edges.inline_margin - root_edges.inline_padding_border;
        let Some(body_edges) = edges(&body_style, containing_width, root_content_box) else {
            return floors;
        };
        if !height_is_auto(&body_style) {
            floors.body_content = content_height(&body_style, &body_edges, root_content_box)
                .map(|height| (body.id, height));
            return floors;
        }
        // The body fills the html element: its border box is the html element's content box
        // less its own margins (§3.7).
        if !body_is_in_flow(&body_style) {
            return floors;
        }
        let body_border_box = root_content_box - body_edges.block_margin;
        let body_content_box = body_border_box - body_edges.block_padding_border;
        floors.body_content = Some((body.id, body_content_box));
        floors.body = Some((
            body.id,
            minimum(
                body_border_box,
                body_content_box,
                body_edges.border_box,
                body_edges.min_height,
            ),
        ));
        floors
    }
}

impl LayoutPassState<'_> {
    /// The height, in pixels, that the percentage height calculation quirk (§3.5) gives a box
    /// with a percentage height in a containing block of `auto` height, as in the
    /// `<table height="100%">` around old mail. `None` where the CSS rules apply.
    pub(crate) fn quirks_percent_height(
        &self,
        node_id: NodeId,
        style: &ComputedValues,
    ) -> Option<f32> {
        let (body_id, body_content) = self.quirks_floors.body_content?;
        let percentage = match &style.get_position().height {
            Size::LengthPercentage(height) => match height.0.unpack() {
                Unpacked::Percentage(percentage) => percentage.0,
                _ => return None,
            },
            _ => return None,
        };
        if is_table_part(style.get_box().display) {
            return None;
        }
        // The body's own percentage resolves against the html element, whose height is then
        // the viewport's unless it is set.
        if node_id == body_id {
            return matches!(style.get_position().box_sizing, BoxSizing::ContentBox)
                .then_some(body_content);
        }
        let mut node = &self.nodes[node_id];
        loop {
            node = &self.nodes[node.layout_parent.get()?];
            if node.id == body_id {
                return Some(percentage * body_content);
            }
            let style = node.primary_styles()?;
            let display = style.get_box().display;
            // A cell, or a flex or grid container, decides itself what a percentage means.
            if is_table_part(display)
                || matches!(display.inside(), DisplayInside::Flex | DisplayInside::Grid)
            {
                return None;
            }
            match &style.get_position().height {
                Size::Auto => {}
                Size::LengthPercentage(height)
                    if matches!(style.get_position().box_sizing, BoxSizing::ContentBox) =>
                {
                    match height.0.unpack() {
                        Unpacked::Length(height) => return Some(percentage * height.px()),
                        _ => return None,
                    }
                }
                _ => return None,
            }
        }
    }
}

impl LayoutPassState<'_> {
    /// Whether the node's block-start and block-end margins are the default ones that the body
    /// and table cells of a quirks-mode document ignore. A margin the page sets is not.
    pub(crate) fn quirky_margins(&self, node: &Node) -> taffy::Line<bool> {
        if self.quirks_mode() != QuirksMode::Quirks {
            return taffy::Line::FALSE;
        }
        let Some(element) = node.data.downcast_element() else {
            return taffy::Line::FALSE;
        };
        let (start, end) = match element.name.local {
            local_name!("p")
            | local_name!("pre")
            | local_name!("xmp")
            | local_name!("listing")
            | local_name!("plaintext") => (true, true),
            local_name!("blockquote")
            | local_name!("dir")
            | local_name!("dl")
            | local_name!("h1")
            | local_name!("h2")
            | local_name!("h3")
            | local_name!("h4")
            | local_name!("h5")
            | local_name!("h6")
            | local_name!("menu")
            | local_name!("ol")
            | local_name!("ul") => (true, false),
            _ => return taffy::Line::FALSE,
        };
        let Some(style) = node.primary_styles() else {
            return taffy::Line::FALSE;
        };
        let guard = self.guard().read();
        let is_default = |longhands| !is_set_by_page(&style, longhands, &guard);
        taffy::Line {
            start: start && is_default([LonghandId::MarginBlockStart, LonghandId::MarginTop]),
            end: end && is_default([LonghandId::MarginBlockEnd, LonghandId::MarginBottom]),
        }
    }

    /// Whether the box is the body or a table cell of a quirks-mode document.
    pub(crate) fn ignores_quirky_margins(&self, node_id: NodeId) -> bool {
        self.quirks_mode() == QuirksMode::Quirks
            && self.nodes[node_id]
                .data
                .downcast_element()
                .is_some_and(|element| {
                    matches!(
                        element.name.local,
                        local_name!("body") | local_name!("td") | local_name!("th")
                    )
                })
    }
}

/// Whether anything but the user agent stylesheet declares one of the longhands.
fn is_set_by_page(
    style: &ComputedValues,
    longhands: [LonghandId; 2],
    guard: &SharedRwLockReadGuard,
) -> bool {
    let Some(rules) = &style.rules else {
        return false;
    };
    rules
        .self_and_ancestors()
        .filter(|rule| rule.cascade_level().origin() != CascadeOrigin::UA)
        .filter_map(|rule| rule.style_source())
        .any(|source| {
            let declarations = source.read(guard);
            longhands
                .iter()
                .any(|id| declarations.contains(PropertyDeclarationId::Longhand(*id)))
        })
}

/// Whether the box is a part of a table other than the table itself.
fn is_table_part(display: Display) -> bool {
    matches!(
        display.inside(),
        DisplayInside::TableCell
            | DisplayInside::TableRow
            | DisplayInside::TableRowGroup
            | DisplayInside::TableHeaderGroup
            | DisplayInside::TableFooterGroup
            | DisplayInside::TableColumn
            | DisplayInside::TableColumnGroup
    )
}

/// The minimum height a box gets, in the terms of its own `box-sizing`.
fn minimum(
    border_box: f32,
    content_box: f32,
    sizes_with_border_box: bool,
    own_min_height: Option<f32>,
) -> f32 {
    let floor = if sizes_with_border_box {
        border_box
    } else {
        content_box
    };
    // The box's own `min-height` is a floor as well, and the larger of the two wins.
    own_min_height.map_or(floor, |own| own.max(floor))
}

/// Whether the box's height is not set, which is when the quirks-mode rules apply to it.
fn height_is_auto(style: &ComputedValues) -> bool {
    matches!(style.get_position().height, Size::Auto)
}

/// The height of the content box of a box with a set height, where a percentage resolves
/// against `containing_height`. `None` for the sizing keywords and `calc()`.
fn content_height(style: &ComputedValues, edges: &Edges, containing_height: f32) -> Option<f32> {
    let Size::LengthPercentage(height) = &style.get_position().height else {
        return None;
    };
    let height = used_length(&height.0, containing_height)?;
    Some(if edges.border_box {
        height - edges.block_padding_border
    } else {
        height
    })
}

/// Whether the body is laid out in flow, which the quirks-mode rules ask for.
fn body_is_in_flow(style: &ComputedValues) -> bool {
    let position = stylo_taffy::convert::position(style.get_box().position);
    if matches!(position, taffy::Position::Absolute | taffy::Position::Fixed) {
        return false;
    }
    #[cfg(feature = "floats")]
    if !matches!(style.clone_float(), style::values::computed::Float::None) {
        return false;
    }
    !is_inline_level(&style.get_box().display)
}

/// Whether the box is inline-level, which the quirks-mode rules exclude.
fn is_inline_level(display: &Display) -> bool {
    match (display.outside(), display.inside()) {
        (DisplayOutside::Inline, _) => true,
        // An inline block is a flow root inside a block, as a flow root is.
        (DisplayOutside::Block, DisplayInside::FlowRoot) => true,
        _ => false,
    }
}

/// The measurements the rules need from a box, or `None` when one of them cannot be known
/// without laying the box out.
fn edges(style: &ComputedValues, containing_width: f32, containing_height: f32) -> Option<Edges> {
    let margin = style.get_margin();
    let block_margin = used_margin(&margin.margin_top, containing_width)?
        + used_margin(&margin.margin_bottom, containing_width)?;
    let inline_margin = used_margin(&margin.margin_left, containing_width)?
        + used_margin(&margin.margin_right, containing_width)?;

    let padding = style.get_padding();
    let block_padding = used_length(&padding.padding_top.0, containing_width)?
        + used_length(&padding.padding_bottom.0, containing_width)?;
    let inline_padding = used_length(&padding.padding_left.0, containing_width)?
        + used_length(&padding.padding_right.0, containing_width)?;

    let border = style.get_border();
    let block_border = border_width(&border.border_top_width, border.border_top_style)
        + border_width(&border.border_bottom_width, border.border_bottom_style);
    let inline_border = border_width(&border.border_left_width, border.border_left_style)
        + border_width(&border.border_right_width, border.border_right_style);

    let min_height = match &style.get_position().min_height {
        Size::Auto => None,
        Size::LengthPercentage(length) => Some(used_length(&length.0, containing_height)?),
        // The sizing keywords are not lengths.
        _ => None,
    };

    Some(Edges {
        block_margin,
        block_padding_border: block_padding + block_border,
        inline_margin,
        inline_padding_border: inline_padding + inline_border,
        border_box: matches!(style.get_position().box_sizing, BoxSizing::BorderBox),
        min_height,
    })
}

/// The used width of a border side, in pixels. A border with no style has no width.
pub(crate) fn border_width(width: &BorderSideWidth, style: BorderStyle) -> f32 {
    if style.none_or_hidden() {
        return 0.0;
    }
    width.0.to_f32_px()
}

/// The used value of a margin, in pixels. A percentage resolves against the containing block's
/// width.
fn used_margin(value: &MarginVal, containing_width: f32) -> Option<f32> {
    match value {
        MarginVal::Auto => Some(0.0),
        MarginVal::LengthPercentage(length) => used_length(length, containing_width),
        // The anchor-sizing functions need the anchor, which the layout has not found yet.
        _ => None,
    }
}

/// The used value of a length or percentage, in pixels, or `None` when it is a `calc()`, which
/// the layout resolves itself.
fn used_length(value: &LengthPercentage, basis: f32) -> Option<f32> {
    match value.unpack() {
        Unpacked::Length(length) => Some(length.px()),
        Unpacked::Percentage(percentage) => Some(percentage.0 * basis),
        Unpacked::Calc(_) => None,
    }
}
