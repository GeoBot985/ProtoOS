#![cfg_attr(not(feature = "std"), no_std)]

//! Experimental GUI APIs and rendering code. Nothing here is a permanent OS ABI.

pub mod app;
pub mod damage;
pub mod event;
pub mod geometry;
pub mod layout;
pub mod renderer;
pub mod shell;
pub mod theme;
pub mod window;

pub use geometry::{Point, Rect, Size};
pub use renderer::{Color, PixelFormat, Surface};
