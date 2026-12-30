//! UI module for NEXUS Sampler desktop application.
//!
//! Organized as:
//! - `theme` — visual design tokens
//! - `navigation` — two-tab shell (PLAY / BIBLIOTECA)
//! - `play` — instrument view, MIDI keyboard, articulations, parameters
//! - `library` — hierarchical browser, library management
//! - `services` — instrument loader, library manager, persistence
//! - `shared` — reusable components

pub mod navigation;
pub mod shared;
pub mod theme;

pub mod library;
pub mod play;
pub mod services;

pub use navigation::{AppTab, Navigation};
