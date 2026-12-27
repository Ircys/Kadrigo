//! The core of Kadrigo: everything except the application window.
//!
//! The path of one file: `scan` -> `preview` -> `ai` -> `write` -> `history`.
//! Originals are only ever read. Metadata always goes into a copy.

pub mod adjust;
pub mod agency;
pub mod ask;
pub mod ai;
pub mod brands;
pub mod check;
pub mod convert;
pub mod dust;
pub mod fill;
pub mod focus;
pub mod fragments;
pub mod history;
pub mod kept;
pub mod look;
pub mod meta;
pub mod moving;
pub mod newer;
pub mod preview;
pub mod retouch;
pub mod scan;
pub mod still;
pub mod tools;
pub mod track;
pub mod trim;
mod turn;
pub mod write;
pub mod shake;
