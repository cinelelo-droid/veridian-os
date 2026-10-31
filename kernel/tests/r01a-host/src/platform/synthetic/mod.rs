//! Synthetic adapters.
//!
//! These are **not** real parsers. They construct platform descriptions
//! that look like they could have come from ACPI or Device Tree,
//! using only the public model API.

/// ACPI-shaped synthetic graphs built through the public builder API.
pub mod acpi_like;
/// Device-Tree-shaped synthetic graphs built through the public builder API.
pub mod device_tree_like;
/// Named acceptance fixtures (minimal, comprehensive, wide hierarchy, etc.).
pub mod fixtures;
