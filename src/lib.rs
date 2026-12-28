//! A scientific calculator in the style of the fx-991ES.
//!
//! `num` holds exact and decimal numbers, `expr` parses, `eval` computes, `calc` is the
//! state machine behind the keys, `view` and `lcd` draw the display and `ui` the face.

// Checked arithmetic returns `Result` or `Option`, so the operator traits do not fit.
#![allow(clippy::should_implement_trait, clippy::excessive_precision)]

pub mod calc;
pub mod editor;
pub mod eval;
pub mod expr;
pub mod input;
pub mod keypad;
pub mod lcd;
pub mod num;
pub mod stat;
pub mod tables;
pub mod ui;
pub mod view;
