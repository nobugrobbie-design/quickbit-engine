//! Static assets embedded in the standalone server binary.

pub const WIDGET_JS: &str = include_str!("../static/widget.js");
pub const WIDGET_CSS: &str = include_str!("../static/widget.css");
pub const DEMO_HTML: &str = include_str!("../static/demo.html");
