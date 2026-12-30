mod build;
mod layout;
mod spans;

pub(crate) use build::build_inline_layout_into;
pub use spans::InlineSpanFragment;
pub(crate) use spans::{BoxedSpan, has_inline_space};
