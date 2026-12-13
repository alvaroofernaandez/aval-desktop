//! Pure rules of the terminal pane: what a selection copies, how a paste is
//! framed, what a search finds and how far the font zooms. The app turns its
//! screen into the line model here (`select::Lines`).

pub mod links;
pub mod paste;
pub mod search;
pub mod select;
pub mod zoom;
