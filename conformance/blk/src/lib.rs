#![cfg_attr(not(feature = "std"), no_std)]

pub mod cases;
pub mod link;
pub mod table;

#[cfg(feature = "std")]
pub mod loopback;

#[cfg(all(test, feature = "std"))]
mod tests;
