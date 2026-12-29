//! Lean, unified mail store and domain engine backed by `megamail-core`.

pub mod agent_drafts;
pub mod avatars;
pub mod catch_up;
pub mod demo;
pub mod mailbox;
pub mod mass_mail;
pub mod mcp;
pub mod preferences;
pub mod reply;
pub mod rules;
pub mod search;
pub mod signatures;
pub mod triage;
pub mod types;

pub use mailbox::MailStore;
pub use mcp::run_mcp_stdio;
pub use rules::{AutoRule, AutoRuleAction, RuleStore};
pub use signatures::{
    ComposeFont, EmailSignature, QuickSnippet, RichComposeOptions, SignatureStyle, TextAlign,
    compose_rich_to_html,
};
pub use types::*;
