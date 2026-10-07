//! Bounded, allocation-free legacy VT-d DMA model over real GuestMem.
//!
//! Host control API only: no guest DMAR table/MMIO frontend is advertised.
//! The existing virtio ACCESS_PLATFORM refusal remains unchanged. Supported:
//! full 16-bit RID lookup, TT=0/2, 2/3/4-level 4K SLPTs, R/W intersection,
//! synchronous global/domain/page IOTLB invalidation and FRCD/FSTS records.
//! PASID/ATS, large leaves, A/D, context caching, and fault MSI are absent.
#![forbid(unsafe_code)]
use crate::virtio::guestmem::GuestMem;
use core::sync::atomic::{Ordering, fence};

pub const PAGE: u64 = 4096;
pub const ADDRESS: u64 = 0x000f_ffff_ffff_f000;
pub const DOMAINS: usize = 8;
pub const CONTEXTS: usize = 16;
pub const CACHE: usize = 16;
pub const FAULTS: usize = 4;
pub const MAX_DMA_BYTES: usize = 16384;
pub const PPF: u32 = 1 << 1;
pub const PFO: u32 = 1;
pub const FRCD_F: u64 = 1 << 63;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Perms {
    pub read: bool,
    pub write: bool,
}
impl Perms {
    pub const RW: Self = Self {
        read: true,
        write: true,
    };
    pub const fn bits(self) -> u64 {
        self.read as u64 | ((self.write as u64) << 1)
    }
    fn intersect(self, word: u64) -> Self {
        Self {
            read: self.read && word & 1 != 0,
            write: self.write && word & 2 != 0,
        }
    }
    fn permits(self, access: Access) -> bool {
        match access {
            Access::Read => self.read,
            Access::Write => self.write,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Access {
    Read,
    Write,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Request {
    pub rid: u16,
    pub iova: u64,
    pub access: Access,
    pub pasid: Option<u32>,
    pub address_type: u8,
}
impl Request {
    pub const fn new(rid: u16, iova: u64, access: Access) -> Self {
        Self {
            rid,
            iova,
            access,
            pasid: None,
            address_type: 0,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Domain {
    pub did: u16,
    pub root: u64,
    pub aw: u8,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Context {
    pub rid: u16,
    pub valid: bool,
    pub did: u16,
    pub translation_type: u8,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scope {
    Global,
    Domain(u16),
    Page { did: u16, base: u64, am: u8 },
}
impl Scope {
    fn matches(self, e: Cached) -> bool {
        match self {
            Self::Global => true,
            Self::Domain(did) => did == e.did,
            Self::Page { did, base, am } => {
                did == e.did && e.page >= base && e.page - base < (PAGE << am)
            }
        }
    }
    fn valid(self) -> bool {
        match self {
            Self::Page { base, am, .. } => {
                am <= 9 && base % (PAGE << am) == 0 && base.checked_add(PAGE << am).is_some()
            }
            _ => true,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Cached {
    pub did: u16,
    pub page: u64,
    pub output: u64,
    pub perms: Perms,
    pub generation: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    Walk,
    Cache,
    Bypass,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Translation {
    pub gpa: u64,
    pub did: Option<u16>,
    pub perms: Perms,
    pub origin: Origin,
    pub generation: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ControlError {
    Capacity,
    MissingDomain,
    DomainExists,
    DomainBusy,
    DeviceBusy,
    BadAddress,
    BadWidth,
    BadScope,
    AlreadyMapped,
    MissingTable,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum FaultReason {
    ContextMissing = 2,
    ContextInvalid = 3,
    AddressWidth = 4,
    WriteDenied = 5,
    ReadDenied = 6,
    PagingInvalid = 7,
    PagingReserved = 12,
    TranslationType = 13,
    InterruptAddress = 14,
    /// Host-model refusal, not an architected VT-d fault-reason encoding.
    /// PASID/ATS requests are outside the advertised legacy model.
    UnsupportedRequest = 0xff,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fault {
    pub request: Request,
    pub reason: FaultReason,
}
impl Fault {
    pub fn words(self) -> [u64; 2] {
        let r = self.request;
        [
            r.iova & !(PAGE - 1),
            FRCD_F
                | ((r.access == Access::Read) as u64) << 62
                | ((r.address_type as u64 & 3) << 60)
                | ((r.pasid.unwrap_or(0) as u64 & 0xf_ffff) << 40)
                | ((self.reason as u64) << 32)
                | ((r.pasid.is_some() as u64) << 31)
                | r.rid as u64,
        ]
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Vtd {
    enabled: bool,
    domains: [Option<Domain>; DOMAINS],
    contexts: [Option<Context>; CONTEXTS],
    cache: [Option<Cached>; CACHE],
    next_victim: usize,
    generation: u64,
    faults: [Option<Fault>; FAULTS],
    overflow: bool,
    pub dma_bytes: u64,
    pub walks: u64,
    pub hits: u64,
    pub denied: u64,
}
impl Vtd {
    pub const fn new() -> Self {
        Self {
            enabled: false,
            domains: [None; DOMAINS],
            contexts: [None; CONTEXTS],
            cache: [None; CACHE],
            next_victim: 0,
            generation: 0,
            faults: [None; FAULTS],
            overflow: false,
            dma_bytes: 0,
            walks: 0,
            hits: 0,
            denied: 0,
        }
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn cached(&self) -> &[Option<Cached>; CACHE] {
        &self.cache
    }
    pub fn context(&self, rid: u16) -> Option<Context> {
        self.contexts
            .iter()
            .flatten()
            .find(|c| c.rid == rid)
            .copied()
    }
    pub fn domain(&self, did: u16) -> Option<Domain> {
        self.domains
            .iter()
            .flatten()
            .find(|d| d.did == did)
            .copied()
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        if self.enabled != enabled {
            self.invalidate(Scope::Global)
                .expect("global scope is valid");
            self.enabled = enabled;
        }
    }
    pub fn create_domain(&mut self, did: u16, root: u64, aw: u8) -> Result<(), ControlError> {
        if self.domain(did).is_some() {
            return Err(ControlError::DomainExists);
        }
        if root & !ADDRESS != 0 {
            return Err(ControlError::BadAddress);
        }
        if aw > 2 {
            return Err(ControlError::BadWidth);
        }
        let slot = self
            .domains
            .iter_mut()
            .find(|d| d.is_none())
            .ok_or(ControlError::Capacity)?;
        *slot = Some(Domain { did, root, aw });
        Ok(())
    }
    pub fn free_domain(&mut self, did: u16) -> Result<(), ControlError> {
        if self
            .contexts
            .iter()
            .flatten()
            .any(|c| c.valid && c.did == did)
        {
            return Err(ControlError::DomainBusy);
        }
        let index = self
            .domains
            .iter()
            .position(|d| d.is_some_and(|d| d.did == did))
            .ok_or(ControlError::MissingDomain)?;
        self.invalidate(Scope::Domain(did))?;
        self.domains[index] = None;
        Ok(())
    }
    /// Trusted host programming, including invalid raw TT/valid/DID forms.
    /// No context cache: visible immediately; old/new DID IOTLBs are fenced.
    pub fn program_context(&mut self, context: Context) -> Result<(), ControlError> {
        let old = self.context(context.rid);
        let index = self
            .contexts
            .iter()
            .position(|c| c.is_some_and(|c| c.rid == context.rid))
            .or_else(|| self.contexts.iter().position(Option::is_none))
            .ok_or(ControlError::Capacity)?;
        if let Some(old) = old {
            self.invalidate(Scope::Domain(old.did))?;
        }
        self.invalidate(Scope::Domain(context.did))?;
        self.contexts[index] = Some(context);
        Ok(())
    }
    /// Attach refuses cross-domain replacement; detach is required first.
    pub fn attach(&mut self, rid: u16, did: u16) -> Result<(), ControlError> {
        self.domain(did).ok_or(ControlError::MissingDomain)?;
        if self
            .context(rid)
            .is_some_and(|c| c.valid && (c.did != did || c.translation_type != 0))
        {
            return Err(ControlError::DeviceBusy);
        }
        self.program_context(Context {
            rid,
            valid: true,
            did,
            translation_type: 0,
        })
    }
    pub fn detach(&mut self, rid: u16) -> Result<(), ControlError> {
        if let Some(index) = self
            .contexts
            .iter()
            .position(|c| c.is_some_and(|c| c.rid == rid))
        {
            let did = self.contexts[index].unwrap().did;
            self.invalidate(Scope::Domain(did))?;
            self.contexts[index] = None;
        }
        Ok(())
    }
    pub fn invalidate(&mut self, scope: Scope) -> Result<usize, ControlError> {
        if !scope.valid() {
            return Err(ControlError::BadScope);
        }
        fence(Ordering::SeqCst);
        let mut removed = 0;
        for entry in &mut self.cache {
            if entry.is_some_and(|e| scope.matches(e)) {
                *entry = None;
                removed += 1;
            }
        }
        self.generation = self.generation.saturating_add(1);
        fence(Ordering::SeqCst);
        Ok(removed)
    }
    fn fail<T>(&mut self, request: Request, reason: FaultReason) -> Result<T, Fault> {
        let fault = Fault { request, reason };
        self.denied = self.denied.saturating_add(1);
        if let Some(slot) = self.faults.iter_mut().find(|f| f.is_none()) {
            *slot = Some(fault);
        } else {
            self.overflow = true;
        }
        Err(fault)
    }
    pub fn fault_words(&self, index: usize) -> Option<[u64; 2]> {
        self.faults.get(index).and_then(|f| f.map(Fault::words))
    }
    pub fn fault_status(&self) -> u32 {
        let first = self.faults.iter().position(Option::is_some);
        (if self.overflow { PFO } else { 0 }) | first.map(|i| PPF | ((i as u32) << 8)).unwrap_or(0)
    }
    pub fn acknowledge_fault(&mut self, index: usize, high: u64) {
        if high & FRCD_F != 0 {
            if let Some(slot) = self.faults.get_mut(index) {
                *slot = None;
            }
        }
    }
    pub fn acknowledge_status(&mut self, value: u32) {
        if value & PFO != 0 {
            self.overflow = false;
        }
    }
    fn denied_reason(access: Access) -> FaultReason {
        match access {
            Access::Read => FaultReason::ReadDenied,
            Access::Write => FaultReason::WriteDenied,
        }
    }
    fn leaf_slot(memory: &GuestMem<'_>, domain: Domain, iova: u64) -> Result<u64, FaultReason> {
        let width = 30 + domain.aw as u32 * 9;
        if iova >> width != 0 {
            return Err(FaultReason::AddressWidth);
        }
        let mut table = domain.root;
        for level in (1..domain.aw + 2).rev() {
            let slot = table + ((iova >> (12 + level as u32 * 9)) & 511) * 8;
            let entry = memory
                .read_obj::<u64>(slot)
                .map_err(|_| FaultReason::PagingInvalid)?;
            if entry & 3 == 0 {
                return Err(FaultReason::PagingInvalid);
            }
            if entry & 0x80 != 0 || entry & 0x4000_0000_0000_0800 != 0 {
                return Err(FaultReason::PagingReserved);
            }
            table = entry & ADDRESS;
        }
        Ok(table + ((iova >> 12) & 511) * 8)
    }
    /// Existing preallocated SLPT directories only. Live overlaps refuse.
    /// A leaf edit and its synchronous page invalidation form one API operation.
    pub fn map_page(
        &mut self,
        memory: &mut GuestMem<'_>,
        did: u16,
        iova: u64,
        gpa: u64,
        perms: Perms,
    ) -> Result<(), ControlError> {
        if iova % PAGE != 0 || gpa & !ADDRESS != 0 || perms.bits() == 0 {
            return Err(ControlError::BadAddress);
        }
        let domain = self.domain(did).ok_or(ControlError::MissingDomain)?;
        let slot = Self::leaf_slot(memory, domain, iova).map_err(|_| ControlError::MissingTable)?;
        if memory
            .read_obj::<u64>(slot)
            .map_err(|_| ControlError::MissingTable)?
            != 0
        {
            return Err(ControlError::AlreadyMapped);
        }
        memory
            .check(gpa, PAGE)
            .map_err(|_| ControlError::BadAddress)?;
        memory
            .write_obj(slot, gpa | perms.bits())
            .map_err(|_| ControlError::MissingTable)?;
        self.invalidate(Scope::Page {
            did,
            base: iova,
            am: 0,
        })?;
        Ok(())
    }
    pub fn unmap_page(
        &mut self,
        memory: &mut GuestMem<'_>,
        did: u16,
        iova: u64,
    ) -> Result<(), ControlError> {
        if iova % PAGE != 0 {
            return Err(ControlError::BadAddress);
        }
        let domain = self.domain(did).ok_or(ControlError::MissingDomain)?;
        let slot = Self::leaf_slot(memory, domain, iova).map_err(|_| ControlError::MissingTable)?;
        memory
            .write_obj(slot, 0u64)
            .map_err(|_| ControlError::MissingTable)?;
        self.invalidate(Scope::Page {
            did,
            base: iova,
            am: 0,
        })?;
        Ok(())
    }
    pub fn translate(
        &mut self,
        memory: &GuestMem<'_>,
        request: Request,
    ) -> Result<Translation, Fault> {
        if !self.enabled {
            return self.finish_translation(
                memory,
                request,
                Translation {
                    gpa: request.iova,
                    did: None,
                    perms: Perms::RW,
                    origin: Origin::Bypass,
                    generation: self.generation,
                },
            );
        }
        if request.pasid.is_some() || request.address_type != 0 {
            return self.fail(request, FaultReason::UnsupportedRequest);
        }
        let context = match self.context(request.rid) {
            Some(c) if c.valid => c,
            _ => return self.fail(request, FaultReason::ContextMissing),
        };
        if context.translation_type == 2 {
            return self.finish_translation(
                memory,
                request,
                Translation {
                    gpa: request.iova,
                    did: Some(context.did),
                    perms: Perms::RW,
                    origin: Origin::Bypass,
                    generation: self.generation,
                },
            );
        }
        if context.translation_type != 0 {
            return self.fail(request, FaultReason::TranslationType);
        }
        let domain = match self.domain(context.did) {
            Some(d) => d,
            None => return self.fail(request, FaultReason::ContextInvalid),
        };
        let page = request.iova & !(PAGE - 1);
        if let Some(e) = self
            .cache
            .iter()
            .flatten()
            .find(|e| e.did == domain.did && e.page == page)
            .copied()
        {
            self.hits = self.hits.saturating_add(1);
            if !e.perms.permits(request.access) {
                return self.fail(request, Self::denied_reason(request.access));
            }
            return self.finish_translation(
                memory,
                request,
                Translation {
                    gpa: e.output | (request.iova & (PAGE - 1)),
                    did: Some(domain.did),
                    perms: e.perms,
                    origin: Origin::Cache,
                    generation: e.generation,
                },
            );
        }
        self.walks = self.walks.saturating_add(1);
        let width = 30 + domain.aw as u32 * 9;
        if request.iova >> width != 0 {
            return self.fail(request, FaultReason::AddressWidth);
        }
        let mut table = domain.root;
        let mut perms = Perms::RW;
        let mut output = 0;
        for level in (0..domain.aw + 2).rev() {
            let slot = table + ((request.iova >> (12 + level as u32 * 9)) & 511) * 8;
            let entry = match memory.read_obj::<u64>(slot) {
                Ok(v) => v,
                Err(_) => return self.fail(request, FaultReason::PagingInvalid),
            };
            // Reserved fields are checked only for a present paging entry.
            if entry & 3 == 0 {
                return self.fail(request, Self::denied_reason(request.access));
            }
            if entry & 0x4000_0000_0000_0800 != 0 || (level != 0 && entry & 0x80 != 0) {
                return self.fail(request, FaultReason::PagingReserved);
            }
            perms = perms.intersect(entry);
            if !perms.permits(request.access) {
                return self.fail(request, Self::denied_reason(request.access));
            }
            if level == 0 {
                output = entry & ADDRESS;
            } else {
                table = entry & ADDRESS;
            }
        }
        let result = Translation {
            gpa: output | (request.iova & (PAGE - 1)),
            did: Some(domain.did),
            perms,
            origin: Origin::Walk,
            generation: self.generation,
        };
        self.finish_translation(memory, request, result)?;
        let entry = Cached {
            did: domain.did,
            page,
            output,
            perms,
            generation: self.generation,
        };
        let index = self
            .cache
            .iter()
            .position(Option::is_none)
            .unwrap_or(self.next_victim);
        self.cache[index] = Some(entry);
        self.next_victim = (index + 1) % CACHE;
        Ok(result)
    }
    fn finish_translation(
        &mut self,
        memory: &GuestMem<'_>,
        request: Request,
        result: Translation,
    ) -> Result<Translation, Fault> {
        if (0xfee0_0000..0xfef0_0000).contains(&result.gpa) {
            return self.fail(request, FaultReason::InterruptAddress);
        }
        if memory.check(result.gpa, 1).is_err() {
            return self.fail(request, FaultReason::PagingInvalid);
        }
        Ok(result)
    }
    fn preflight(
        &mut self,
        memory: &GuestMem<'_>,
        request: Request,
        len: usize,
    ) -> Result<([u64; 5], usize), Fault> {
        if len > MAX_DMA_BYTES || request.iova.checked_add(len as u64).is_none() {
            return self.fail(request, FaultReason::AddressWidth);
        }
        let mut pages = [0u64; 5];
        let mut done = 0usize;
        let mut count = 0;
        while done < len {
            let mut part = request;
            part.iova += done as u64;
            let n = core::cmp::min(len - done, (PAGE - (part.iova & (PAGE - 1))) as usize);
            let t = self.translate(memory, part)?;
            if memory.check(t.gpa, n as u64).is_err() {
                return self.fail(part, FaultReason::PagingInvalid);
            }
            pages[count] = t.gpa;
            count += 1;
            done += n;
        }
        Ok((pages, count))
    }
    pub fn dma_read(
        &mut self,
        memory: &GuestMem<'_>,
        mut request: Request,
        output: &mut [u8],
    ) -> Result<(), Fault> {
        request.access = Access::Read;
        let (pages, count) = self.preflight(memory, request, output.len())?;
        let mut done = 0;
        for &gpa in &pages[..count] {
            let n = core::cmp::min(output.len() - done, (PAGE - (gpa & (PAGE - 1))) as usize);
            memory
                .copy_out(gpa, &mut output[done..done + n])
                .expect("preflight checked immutable RAM extent");
            done += n;
        }
        self.dma_bytes = self.dma_bytes.saturating_add(done as u64);
        Ok(())
    }
    pub fn dma_write(
        &mut self,
        memory: &mut GuestMem<'_>,
        mut request: Request,
        input: &[u8],
    ) -> Result<(), Fault> {
        request.access = Access::Write;
        let (pages, count) = self.preflight(memory, request, input.len())?;
        let mut done = 0;
        for &gpa in &pages[..count] {
            let n = core::cmp::min(input.len() - done, (PAGE - (gpa & (PAGE - 1))) as usize);
            memory
                .copy_in(gpa, &input[done..done + n])
                .expect("preflight checked exclusive RAM extent");
            done += n;
        }
        self.dma_bytes = self.dma_bytes.saturating_add(done as u64);
        Ok(())
    }
}
