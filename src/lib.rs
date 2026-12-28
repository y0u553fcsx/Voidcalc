//! A simple-to-scientific calculator with the functions of the fx-991ES.
//!
//! `num` holds exact and decimal numbers, `expr` parses, `eval` computes, `calc` is the
//! calculator's state machine, `app` the pages around it. `typeset` lays out textbook
//! notation, `art` draws, and `paint`, `display` and `graph` put a page on screen.

// Checked arithmetic returns `Result` or `Option`, so the operator traits do not fit.
#![allow(clippy::should_implement_trait, clippy::excessive_precision)]

pub mod app;
pub mod art;
pub mod calc;
pub mod convert;
pub mod date;
pub mod display;
pub mod editor;
pub mod eval;
pub mod expr;
pub mod graph;
pub mod input;
#[cfg(windows)]
pub mod install;
pub mod lang;
pub mod num;
pub mod paint;
pub mod stat;
pub mod tables;
pub mod settings;
pub mod setup;
pub mod themes;
pub mod typeset;
pub mod update;
pub mod view;
