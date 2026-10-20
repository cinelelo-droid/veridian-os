//! Fixed-size neighbour table (IPv4 → MAC).
//!
//! Eight slots, oldest-insert eviction, refresh-in-place on re-learn.
//! Pure state: the device loop feeds every accepted ARP reply through
//! [`ArpTable::learn`] and every send resolves through
//! [`ArpTable::lookup`].

pub const ARP_MAX: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpEntry {
    pub ip: [u8; 4],
    pub mac: [u8; 6],
    pub age: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct ArpTable {
    entries: [Option<ArpEntry>; ARP_MAX],
    clock: u32,
}

impl ArpTable {
    pub const fn new() -> Self {
        Self {
            entries: [None; ARP_MAX],
            clock: 0,
        }
    }

    fn tick(&mut self) {
        self.clock = self.clock.wrapping_add(1);
    }

    /// Insert or refresh `ip → mac`. A full table evicts the oldest
    /// entry. Duplicate entries for the same IP never accumulate.
    pub fn learn(&mut self, ip: [u8; 4], mac: [u8; 6]) {
        self.tick();
        let now = self.clock;
        let mut oldest_idx = 0usize;
        let mut oldest_age = u32::MAX;
        for i in 0..ARP_MAX {
            match self.entries[i] {
                Some(e) if e.ip == ip => {
                    self.entries[i] = Some(ArpEntry { ip, mac, age: now });
                    return;
                }
                Some(e) => {
                    if e.age < oldest_age {
                        oldest_age = e.age;
                        oldest_idx = i;
                    }
                }
                None => {
                    self.entries[i] = Some(ArpEntry { ip, mac, age: now });
                    return;
                }
            }
        }
        self.entries[oldest_idx] = Some(ArpEntry { ip, mac, age: now });
    }

    pub fn lookup(&self, ip: [u8; 4]) -> Option<[u8; 6]> {
        self.entries
            .iter()
            .flatten()
            .find(|e| e.ip == ip)
            .map(|e| e.mac)
    }

    pub fn len(&self) -> usize {
        self.entries.iter().filter(|e| e.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(n: u8) -> [u8; 4] {
        [10, 0, 2, n]
    }
    fn mac(n: u8) -> [u8; 6] {
        [0x02, 0, 0, 0, 0, n]
    }

    #[test]
    fn learn_lookup_and_refresh() {
        let mut t = ArpTable::new();
        assert!(t.is_empty());
        t.learn(ip(2), mac(2));
        assert_eq!(t.lookup(ip(2)), Some(mac(2)));
        t.learn(ip(2), mac(9));
        assert_eq!(t.lookup(ip(2)), Some(mac(9)));
        assert_eq!(t.len(), 1);
        assert_eq!(t.lookup(ip(3)), None);
    }

    #[test]
    fn full_table_evicts_oldest() {
        let mut t = ArpTable::new();
        for n in 1..=ARP_MAX as u8 {
            t.learn(ip(n), mac(n));
        }
        assert_eq!(t.len(), ARP_MAX);
        // ip(1) is oldest; a ninth learn evicts it.
        t.learn(ip(100), mac(100));
        assert_eq!(t.len(), ARP_MAX);
        assert_eq!(t.lookup(ip(1)), None);
        assert_eq!(t.lookup(ip(100)), Some(mac(100)));
        // Refresh ip(2) so ip(3) becomes the oldest, then evict again.
        t.learn(ip(2), mac(2));
        t.learn(ip(101), mac(101));
        assert_eq!(t.lookup(ip(3)), None);
        assert_eq!(t.lookup(ip(2)), Some(mac(2)));
        assert_eq!(t.lookup(ip(101)), Some(mac(101)));
    }
}
