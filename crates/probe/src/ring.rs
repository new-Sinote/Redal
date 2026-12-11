//! Bounded, GOP-aligned ring of encoded packets.
//!
//! Only compressed data is stored. The encode path takes the lock for a few pointer copies per
//! packet; a save takes [`PacketRing::snapshot`] (shared-payload clones) and muxes without it.
//!
//! Every limit is independent and the ring evicts when *any* of them is exceeded, dropping whole
//! GOPs from the front. The front is therefore always a keyframe (once a keyframe has arrived),
//! which is what makes a clip start legal by construction. A saved clip is between
//! `max_duration - one GOP` and `max_duration` long.

use std::collections::VecDeque;
use std::sync::Arc;

/// One encoded access unit. The payload is shared with any snapshot that is being muxed.
#[derive(Clone, Debug)]
pub struct Packet {
    pub data: Arc<Vec<u8>>,
    pub pts_100ns: i64,
    pub duration_100ns: i64,
    pub keyframe: bool,
    /// Encoder-stream generation, stamped by the ring at push time (0 = unstamped).
    /// A bump (device loss / encoder rebuild, Step 5) starts a new generation so a save
    /// can never mix packets from two different streams.
    pub generation: u64,
}

impl Packet {
    pub fn new(data: Vec<u8>, pts_100ns: i64, duration_100ns: i64, keyframe: bool) -> Self {
        Self {
            data: Arc::new(data),
            pts_100ns,
            duration_100ns,
            keyframe,
            generation: 0,
        }
    }
}

/// Independent caps. The ring evicts when any one of them is exceeded.
#[derive(Clone, Copy, Debug)]
pub struct RingConfig {
    pub max_bytes: usize,
    pub max_packets: usize,
    pub max_duration_100ns: i64,
    /// Eviction never takes the ring below this many GOPs, so a save always has a clip.
    pub min_gops: usize,
}

impl RingConfig {
    /// The shape a 30 s clip history needs for a given encoder setting.
    pub fn for_clip(bitrate_bps: u32, fps: u32, clip_seconds: u32, gop_frames: u32) -> Self {
        let gop_100ns = gop_frames as i64 * 10_000_000 / fps.max(1) as i64;
        let one_second_bytes = bitrate_bps as usize / 8;
        let seconds = clip_seconds as usize + 2;
        Self {
            // 25 % over bitrate x time: VBR peaks, plus a pair of GOPs of headroom.
            max_bytes: one_second_bytes * seconds + one_second_bytes / 4,
            max_packets: (clip_seconds as usize + 2) * fps.max(1) as usize,
            max_duration_100ns: clip_seconds as i64 * 10_000_000 + gop_100ns,
            min_gops: 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RingStats {
    pub bytes: usize,
    pub packets: usize,
    pub gops: usize,
    pub duration_100ns: i64,
    pub dropped_gops: u64,
    pub generation: u64,
    pub active_leases: usize,
    /// Payload bytes pinned by live snapshots (a save in flight). Counted separately from
    /// `bytes` because a lease's packets may already have been evicted from the ring.
    pub leased_bytes: usize,
}

/// An immutable view of the ring, taken under the lock and muxed without it.
///
/// A snapshot is a *lease*: taking it registers its byte cost in the ring's lease registry
/// ([`PacketRing::stats`]), and the caller must hand the lease back with
/// [`PacketRing::release_lease`] once the mux is done, success or failure. Live leases are
/// what make "evicted from the ring" ≠ "freed": the `Arc` payloads stay alive until the
/// snapshot is dropped, and the registry makes that pinned cost visible instead of silent.
#[derive(Debug)]
pub struct Snapshot {
    pub packets: Vec<Packet>,
    pub lease_id: u64,
    /// Generation of every packet in this snapshot (all packets share it by construction).
    pub generation: u64,
    /// Sum of payload lengths pinned by this lease.
    pub bytes: usize,
}

impl Snapshot {
    pub fn duration_100ns(&self) -> i64 {
        match (self.packets.first(), self.packets.last()) {
            (Some(first), Some(last)) => (last.pts_100ns + last.duration_100ns) - first.pts_100ns,
            _ => 0,
        }
    }
}

pub struct PacketRing {
    packets: VecDeque<Packet>,
    bytes: usize,
    gops: usize,
    config: RingConfig,
    dropped_gops: u64,
    generation: u64,
    next_lease_id: u64,
    /// (lease id, pinned bytes) for every snapshot the muxer still holds.
    leases: Vec<(u64, usize)>,
}

impl PacketRing {
    pub fn new(config: RingConfig) -> Self {
        Self {
            packets: VecDeque::new(),
            bytes: 0,
            gops: 0,
            config,
            dropped_gops: 0,
            generation: 1,
            next_lease_id: 1,
            leases: Vec::new(),
        }
    }

    pub fn push(&mut self, mut packet: Packet) {
        // Nothing before the first keyframe can start a clip, so it is never stored. That makes
        // "the front is a keyframe" true by construction, with no repair pass.
        if !packet.keyframe && self.gops == 0 {
            return;
        }
        packet.generation = self.generation;
        if packet.keyframe {
            self.gops += 1;
        }
        self.bytes += packet.data.len();
        self.packets.push_back(packet);
        self.evict();
    }

    // Called by the Step 5 device-loss recovery path; until then only tests exercise it.
    #[allow(dead_code)]
    /// Start a new stream generation (encoder rebuilt after device loss). Stored packets
    /// belong to the dead stream and are dropped; snapshots already taken keep their own
    /// generation tag and their `Arc` payloads, so an in-flight save is never corrupted,
    /// but no new snapshot can mix generations.
    pub fn bump_generation(&mut self) {
        self.generation += 1;
        self.packets.clear();
        self.bytes = 0;
        self.gops = 0;
    }

    /// Clone the ring for a save, registering a lease. Shared payloads only: no encoded
    /// bytes are copied. The caller must [`release_lease`](Self::release_lease) afterwards.
    pub fn snapshot(&mut self) -> Snapshot {
        let packets: Vec<Packet> = self.packets.iter().cloned().collect();
        let bytes = packets.iter().map(|packet| packet.data.len()).sum();
        let lease_id = self.next_lease_id;
        self.next_lease_id += 1;
        self.leases.push((lease_id, bytes));
        Snapshot {
            packets,
            lease_id,
            generation: self.generation,
            bytes,
        }
    }

    /// Hand a finished save's lease back. Unknown ids are ignored (double release is a bug
    /// the caller should hear about in debug, never a crash in release).
    pub fn release_lease(&mut self, lease_id: u64) {
        self.leases.retain(|(id, _)| *id != lease_id);
    }

    pub fn stats(&self) -> RingStats {
        RingStats {
            bytes: self.bytes,
            packets: self.packets.len(),
            gops: self.gops,
            duration_100ns: self.duration_100ns(),
            dropped_gops: self.dropped_gops,
            generation: self.generation,
            active_leases: self.leases.len(),
            leased_bytes: self.leases.iter().map(|(_, bytes)| *bytes).sum(),
        }
    }

    fn duration_100ns(&self) -> i64 {
        match (self.packets.front(), self.packets.back()) {
            (Some(first), Some(last)) => (last.pts_100ns + last.duration_100ns) - first.pts_100ns,
            _ => 0,
        }
    }

    fn over_budget(&self) -> bool {
        self.bytes > self.config.max_bytes
            || self.packets.len() > self.config.max_packets
            || self.duration_100ns() > self.config.max_duration_100ns
    }

    fn evict(&mut self) {
        // A save still needs a clip, so eviction stops at min_gops; and `drop_front_gop` never
        // cuts the last GOP, which covers min_gops == 0.
        while self.over_budget() {
            if self.gops <= self.config.min_gops.max(1) || !self.drop_front_gop() {
                return;
            }
        }
    }

    /// Drop exactly one GOP from the front. The last GOP is never cut in half.
    fn drop_front_gop(&mut self) -> bool {
        let mut end = 1;
        while end < self.packets.len() && !self.packets[end].keyframe {
            end += 1;
        }
        if end >= self.packets.len() {
            return false; // a single GOP remains
        }
        for _ in 0..end {
            let dropped = self.packets.pop_front().expect("counted");
            self.bytes -= dropped.data.len();
        }
        self.gops -= 1;
        self.dropped_gops += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: i64 = 166_667; // 60 fps in 100 ns units
    const GOP: usize = 60;

    fn gop(n: usize, index: usize) -> Vec<Packet> {
        (0..GOP)
            .map(|i| {
                Packet::new(
                    vec![index as u8; n],
                    (index * GOP + i) as i64 * FRAME,
                    FRAME,
                    i == 0,
                )
            })
            .collect()
    }

    fn push_gop(ring: &mut PacketRing, n: usize, index: usize) {
        for packet in gop(n, index) {
            ring.push(packet);
        }
    }

    fn check_invariants(ring: &PacketRing) {
        let stats = ring.stats();
        assert_eq!(
            stats.bytes,
            ring.packets.iter().map(|p| p.data.len()).sum::<usize>(),
            "byte count must be the sum of payload lengths"
        );
        assert_eq!(
            stats.gops,
            ring.packets.iter().filter(|p| p.keyframe).count(),
            "GOP count must be the keyframe count"
        );
        if let Some(front) = ring.packets.front() {
            assert!(front.keyframe, "front packet must be a keyframe");
        }
        assert_eq!(stats.generation, ring.generation);
        assert_eq!(
            stats.leased_bytes,
            ring.leases.iter().map(|(_, bytes)| *bytes).sum::<usize>()
        );
        assert!(
            ring.packets.iter().all(|p| p.generation == ring.generation),
            "stored packets must all belong to the current generation"
        );
    }

    #[test]
    fn keeps_every_gop_while_under_budget() {
        let mut ring = PacketRing::new(RingConfig {
            max_bytes: usize::MAX,
            max_packets: usize::MAX,
            max_duration_100ns: i64::MAX,
            min_gops: 2,
        });
        for index in 0..100 {
            push_gop(&mut ring, 1024, index);
        }
        let stats = ring.stats();
        assert_eq!(stats.packets, 100 * GOP);
        assert_eq!(stats.gops, 100);
        assert_eq!(stats.bytes, 100 * GOP * 1024);
        assert_eq!(stats.dropped_gops, 0);
        check_invariants(&ring);
    }

    #[test]
    fn byte_cap_evicts_whole_gops_from_the_front() {
        let mut ring = PacketRing::new(RingConfig {
            max_bytes: 10 * GOP * 1024,
            max_packets: usize::MAX,
            max_duration_100ns: i64::MAX,
            min_gops: 2,
        });
        for index in 0..100 {
            push_gop(&mut ring, 1024, index);
        }
        let stats = ring.stats();
        assert_eq!(stats.gops, 10, "exactly the byte budget survives");
        assert_eq!(stats.packets, 10 * GOP);
        assert_eq!(stats.dropped_gops, 90);
        check_invariants(&ring);
    }

    #[test]
    fn duration_cap_and_reported_range() {
        let clip_seconds = 4;
        let config = RingConfig {
            max_bytes: usize::MAX,
            max_packets: usize::MAX,
            max_duration_100ns: clip_seconds as i64 * 10_000_000,
            min_gops: 2,
        };
        let mut ring = PacketRing::new(config);
        for index in 0..20 {
            push_gop(&mut ring, 64, index);
        }
        let stats = ring.stats();
        // Whole-GOP eviction means the ring lands between N - GOP and N.
        let gop_100ns = GOP as i64 * FRAME;
        assert!(stats.duration_100ns <= clip_seconds as i64 * 10_000_000);
        assert!(stats.duration_100ns > clip_seconds as i64 * 10_000_000 - gop_100ns);
        check_invariants(&ring);
    }

    #[test]
    fn packet_cap_is_independent_of_bytes() {
        let mut ring = PacketRing::new(RingConfig {
            max_bytes: usize::MAX,
            max_packets: 5 * GOP,
            max_duration_100ns: i64::MAX,
            min_gops: 1,
        });
        for index in 0..20 {
            push_gop(&mut ring, 8, index);
        }
        let stats = ring.stats();
        assert_eq!(stats.packets, 5 * GOP);
        assert_eq!(stats.gops, 5);
        check_invariants(&ring);
    }

    #[test]
    fn min_gops_survives_an_impossible_budget() {
        let mut ring = PacketRing::new(RingConfig {
            max_bytes: 1,
            max_packets: 1,
            max_duration_100ns: 1,
            min_gops: 2,
        });
        for index in 0..10 {
            push_gop(&mut ring, 4096, index);
        }
        let stats = ring.stats();
        // Over budget on purpose: refusing to save is worse than briefly over the byte cap.
        assert_eq!(stats.gops, 2, "never evicts below min_gops");
        assert_eq!(stats.bytes, 2 * GOP * 4096);
        check_invariants(&ring);
    }

    #[test]
    fn snapshot_is_immune_to_later_eviction() {
        let mut ring = PacketRing::new(RingConfig {
            max_bytes: 3 * GOP * 1024,
            max_packets: usize::MAX,
            max_duration_100ns: i64::MAX,
            min_gops: 2,
        });
        for index in 0..6 {
            push_gop(&mut ring, 1024, index);
        }
        let snapshot = ring.snapshot();
        assert_eq!(snapshot.packets.len(), 3 * GOP);
        let before = snapshot.duration_100ns();
        for index in 6..20 {
            push_gop(&mut ring, 1024, index);
        }
        assert_eq!(snapshot.packets.len(), 3 * GOP, "snapshot must not change");
        assert_eq!(snapshot.duration_100ns(), before);
        assert!(snapshot.packets[0].keyframe);
        check_invariants(&ring);
    }

    #[test]
    fn non_keyframes_before_the_first_keyframe_are_ignored() {
        let mut ring = PacketRing::new(RingConfig {
            max_bytes: usize::MAX,
            max_packets: usize::MAX,
            max_duration_100ns: i64::MAX,
            min_gops: 2,
        });
        for i in 1..5 {
            ring.push(Packet::new(vec![0; 16], i * FRAME, FRAME, false));
        }
        assert_eq!(
            ring.stats().packets,
            0,
            "no clip can start before a keyframe"
        );
        ring.push(Packet::new(vec![0; 16], 5 * FRAME, FRAME, true));
        assert_eq!(ring.stats().packets, 1);
        assert_eq!(ring.snapshot().packets[0].pts_100ns, 5 * FRAME);
        check_invariants(&ring);
    }

    #[test]
    fn lease_registry_tracks_bytes_and_release_clears_it() {
        let mut ring = PacketRing::new(RingConfig {
            max_bytes: 3 * GOP * 1024,
            max_packets: usize::MAX,
            max_duration_100ns: i64::MAX,
            min_gops: 2,
        });
        for index in 0..6 {
            push_gop(&mut ring, 1024, index);
        }
        let snapshot = ring.snapshot();
        assert_eq!(snapshot.bytes, 3 * GOP * 1024);
        assert_eq!(snapshot.generation, 1);
        assert!(snapshot.packets.iter().all(|p| p.generation == 1));
        let stats = ring.stats();
        assert_eq!(stats.active_leases, 1);
        assert_eq!(stats.leased_bytes, snapshot.bytes);

        // Evict everything the snapshot holds: the lease still pins (and reports) its bytes.
        for index in 6..20 {
            push_gop(&mut ring, 1024, index);
        }
        assert_eq!(ring.stats().leased_bytes, snapshot.bytes);

        ring.release_lease(snapshot.lease_id);
        let stats = ring.stats();
        assert_eq!(stats.active_leases, 0);
        assert_eq!(stats.leased_bytes, 0);
        // Double release is ignored, never a panic or a negative count.
        ring.release_lease(snapshot.lease_id);
        assert_eq!(ring.stats().active_leases, 0);
        check_invariants(&ring);
    }

    #[test]
    fn generation_bump_drops_old_stream_and_stamps_new_packets() {
        let mut ring = PacketRing::new(RingConfig {
            max_bytes: usize::MAX,
            max_packets: usize::MAX,
            max_duration_100ns: i64::MAX,
            min_gops: 2,
        });
        push_gop(&mut ring, 64, 0);
        let before = ring.snapshot();
        assert_eq!(before.generation, 1);
        ring.release_lease(before.lease_id);

        ring.bump_generation();
        let stats = ring.stats();
        assert_eq!(stats.generation, 2);
        assert_eq!(
            stats.packets, 0,
            "old-stream packets are dropped, not mixed"
        );
        assert_eq!(stats.bytes, 0);
        assert_eq!(stats.gops, 0);

        push_gop(&mut ring, 64, 1);
        let after = ring.snapshot();
        assert_eq!(after.generation, 2);
        assert!(after.packets.iter().all(|p| p.generation == 2));
        assert!(after.packets[0].keyframe);
        ring.release_lease(after.lease_id);
        check_invariants(&ring);
    }

    #[test]
    fn fuzz_push_snapshot_invariants() {
        // Deterministic LCG: a fixed seed keeps the failure reproducible.
        let mut seed = 0x5EED_1234u64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            seed >> 33
        };
        let mut ring = PacketRing::new(RingConfig {
            max_bytes: 40 * 1024,
            max_packets: 300,
            max_duration_100ns: 2_000_000,
            min_gops: 2,
        });
        let mut pts = 0i64;
        let mut taken: Option<(Snapshot, usize, i64)> = None;
        for _ in 0..10_000 {
            if next() % 97 == 0 {
                // Releasing the previous lease first keeps the registry a model of live saves.
                if let Some((previous, _, _)) = taken.take() {
                    ring.release_lease(previous.lease_id);
                }
                let snapshot = ring.snapshot();
                let len = snapshot.packets.len();
                let span = snapshot.duration_100ns();
                taken = Some((snapshot, len, span));
            }
            let keyframe = next() % GOP as u64 == 0;
            let len = (next() % 900 + 40) as usize;
            ring.push(Packet::new(vec![0; len], pts, FRAME, keyframe));
            pts += FRAME;
            check_invariants(&ring);
            if let Some((snapshot, len, span)) = &taken {
                // A snapshot is a private, immutable copy: it must not change under eviction.
                assert_eq!(snapshot.packets.len(), *len);
                assert_eq!(snapshot.duration_100ns(), *span);
                if let Some(front) = snapshot.packets.first() {
                    assert!(front.keyframe, "a snapshot always starts on a keyframe");
                }
            }
        }
        let stats = ring.stats();
        assert!(stats.gops >= 2);
        assert!(stats.bytes <= ring.config.max_bytes || stats.gops == 2);
    }
}
