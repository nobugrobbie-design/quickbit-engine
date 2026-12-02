//! Widget event filtering, signal conversion, and response decisions.
//!
//! The HTTP handlers stay thin; this module owns the widget-specific
//! translation between browser events and engine signals.

mod action;
mod chat;
mod decision;
mod events;

pub use action::{action_for, WidgetAction};
pub use chat::{chat_prompt, extract_reply, ChatMessage};
pub use decision::decision_for_signals;
pub use events::{prepare_events, PreparedEvent, PreparedEvents, WidgetEvent, WidgetEventsRequest};

#[cfg(test)]
mod tests;
