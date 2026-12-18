//! Pure logic of aval desktop: no GPUI, no I/O, no clock.

pub mod agents;
pub mod app_life;
pub mod checklist;
pub mod composer;
pub mod conversation;
pub mod decisions;
pub mod dialogs;
pub mod git;
pub mod hub;
pub mod hub_backups;
pub mod hub_decks;
pub mod hub_destroy;
pub mod hub_guard;
pub mod hub_memory;
pub mod hub_notes;
pub mod hub_relay;
pub mod hub_run;
pub mod hub_secrets;
pub mod hub_skills;
pub mod i18n;
pub mod inbox;
pub mod kanban;
pub mod keys;
pub mod nav;
pub mod onboarding;
pub mod panels;
pub mod plan;
pub mod review;
pub mod settings;
pub mod shell;
pub mod terminal;
pub mod update;
pub mod usage;
pub mod water;
pub mod workspace;

pub const NAME: &str = env!("CARGO_PKG_NAME");
