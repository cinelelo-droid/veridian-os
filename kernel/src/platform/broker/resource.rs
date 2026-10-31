//! Resource bundle handed to drivers (sandbox lib.rs:36-56, verbatim;
//! authority type re-rooted to the kernel adapter).

use super::authority::DmaDomainAuthority;
use crate::platform::interrupt::Route;

#[derive(Debug)]
pub struct ResourceBundle<const MAX_RANGES: usize> {
    pub(super) dma_authority: DmaDomainAuthority<MAX_RANGES>,
    pub(super) interrupt_route: Option<Route>,
}

impl<const MAX_RANGES: usize> ResourceBundle<MAX_RANGES> {
    pub fn dma_authority(&self) -> &DmaDomainAuthority<MAX_RANGES> {
        &self.dma_authority
    }

    pub fn interrupt_route(&self) -> Option<Route> {
        self.interrupt_route
    }
}
