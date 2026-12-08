pub mod boot;
pub mod contexts;
pub mod exceptions;
#[cfg(feature = "gui")]
pub mod gui;
#[cfg(feature = "gui20-module")]
pub mod gui20;
#[cfg(feature = "gui21")]
pub mod gui21;
#[cfg(feature = "gui22")]
pub mod gui22;
pub mod m02;
pub mod m03;
pub mod m04;
pub mod memory;
pub mod paging;
#[cfg(feature = "r10")]
pub mod r10;
#[cfg(feature = "r11")]
pub mod r11;
#[cfg(feature = "r2")]
pub mod r2;
#[cfg(feature = "r3")]
pub mod r3;
#[cfg(feature = "r4")]
pub mod r4;
#[cfg(feature = "r5")]
pub mod r5;
#[cfg(any(feature = "r6", feature = "r7"))]
pub mod r6;
#[cfg(feature = "r7")]
pub mod r7;
#[cfg(feature = "r8")]
pub mod r8;
#[cfg(any(
    feature = "gui",
    feature = "s01",
    feature = "s01-mbr",
    feature = "s01-negative",
    feature = "s01-mbr-negative",
    feature = "gui21"
))]
pub mod fat_ramdisk;
#[cfg(any(
    feature = "gui",
    feature = "s01-g0",
    feature = "s01",
    feature = "s01-mbr",
    feature = "s01-negative",
    feature = "s01-mbr-negative"
))]
pub mod s01_g0;
