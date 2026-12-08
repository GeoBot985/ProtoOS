#![cfg_attr(not(feature = "std"), no_std)]

//! Experimental GUI APIs and rendering code. Nothing here is a permanent OS ABI.

#[cfg(feature = "std")]
pub mod api;
pub mod app;
pub mod applications;
pub mod damage;
pub mod desktop;
pub mod dialog;
#[cfg(feature = "dos-console")]
pub mod dos_catalog;
#[cfg(all(feature = "dos-hello", not(feature = "dos-console")))]
mod dos_catalog;
#[cfg(feature = "dos-hello")]
pub mod dos_execution;
pub mod event;
pub mod file_explorer;
pub mod geometry;
pub mod icon;
pub mod input;
pub mod layout;
pub mod menu;
pub mod renderer;
pub mod runtime;
pub mod shell;
pub mod theme;
pub mod widgets;
pub mod window;

pub use geometry::{Point, Rect, Size};
pub use renderer::{Color, PixelFormat, Surface};
