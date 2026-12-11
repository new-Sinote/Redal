# Encoded-packet ring buffer

## What it stores

Only compressed data: video packets from the MFT and AAC packets from the audio encoder.
A 5-minute 1080p60 buffer at 20 Mbit/s is ~750 MB of compressed data, versus tens of GB of raw
frames. Never buffer raw frames for a clip history.

## Layout

```rust
pub struct RingConfig {
    pub max_bytes: usize,        // hard cap, e.g. 768 * 1024 * 1024
    pub max_duration: Duration,  // product setting, e.g. 300 s
    pub min_gop_headroom: usize, // never drop below 2 complete GOPs
}

pub struct PacketRing {
    packets: VecDeque<Packet>,
    bytes: usize,
    first_pts: Option<MediaTs>,
    gop_index: VecDeque<GopSpan>,   // (start_seq, keyframe_pts, end_seq)
}

pub struct GopSpan {
    pub start_seq: u64,   // index of the keyframe packet
    pub end_seq: u64,     // last packet of this GOP (exclusive)
    pub start_pts: MediaTs,
}
```

`VecDeque<Packet>` with `Arc<[u8]>` payloads: pushing/popping is O(1) and cheap, and a clip
snapshot clones `Arc`s (refcount bumps), not data.

## Eviction

Evict from the **front**, whole GOPs only, until all three budgets pass:

```text
while bytes > max_bytes || duration > max_duration {
    drop_gop(front_gop)          // increments drop counter
}
```

- Dropping mid-GOP leaves a buffer whose first packet is a P-frame; the next clip would start
  with garbage. Never do it.
- Keep at least `min_gop_headroom` (2 GOPs) so a save request never arrives with zero usable
  history.
- After dropping, the buffer's `first_pts` moves forward; new clips simply cannot start before
  it. That is correct behavior, and the UI should show the actual bufferable range.

## GOP index maintenance

- On `push`: if `packet.keyframe`, start a new `GopSpan`.
- On `pop_front` of a keyframe that is not the last span, remove that span.
- The index must stay consistent with the deque under every path (push, evict, clear). A unit
  test that fuzzes pushes/evictions and asserts `gop_index` invariants is worth writing on day
  one.

## Snapshot for saving

```rust
pub fn snapshot(&self) -> (Vec<Packet>, Option<MediaTs> /* first usable pts */) {
    // called with the lock held; clones Arcs only
    (self.packets.iter().cloned().collect(), self.packets.front().map(|p| p.pts))
}
```

- Cloning `Arc<[u8]>` is an atomic increment per packet; for 18,000 packets (5 min at 60 fps)
  that is microseconds.
- Do not hold the lock while muxing. Drop the guard immediately after the snapshot.
- The snapshot is immutable; the live ring may evict concurrently without affecting it. This is
  why payloads must be `Arc`, not slices into a shared arena the ring can recycle.

## Seeking to a clip start

```text
fn keyframe_at_or_before(pts: MediaTs) -> Option<usize>
```

Walk GOP spans backward from the newest; return the last span with `start_pts <= pts`.
Because spans are ordered, a binary search over `start_pts` works. Linear is fine at these sizes
but the invariant (ordered, disjoint) must be tested.

## Threading model

| Thread | Access |
| --- | --- |
| encoder callback | `push` (brief lock) |
| audio encoder | `push_audio` (brief lock) |
| clip save | `snapshot` (brief lock), then mux unlocked |
| UI/heartbeat | `stats()` (brief lock) |

Use `Mutex<PacketRing>`; contention is negligible because every critical section is pointer
work. Do not use `RwLock` and then hold the read lock for the whole mux — that starves the
encoder and causes drops.

## Memory accounting

Track `bytes` as the sum of `data.len()` (not capacity, not `size_of::<Packet>()`). Add a small
fixed per-packet overhead (say 64 bytes) if you want an honest RSS estimate. Expose:

```rust
pub struct RingStats {
    pub bytes: usize,
    pub packets: usize,
    pub gops: usize,
    pub first_pts: Option<MediaTs>,
    pub last_pts: Option<MediaTs>,
    pub dropped_gops: u64,
}
```

Log `RingStats` in the heartbeat. If `bytes` approaches `max_bytes` during normal play, the
duration setting is too generous for the bitrate — tell the user instead of silently degrading.

## Anti-patterns

- `Vec<Packet>` + `remove(0)` — O(n) per frame, quadratic over a session.
- Storing `Vec<u8>` by value in the snapshot — copies hundreds of MB on every clip.
- Unbounded `VecDeque` "we'll trim later" — the recorder eats RAM until the user notices.
- Dropping arbitrary packets when full — corrupts every future clip.
- Re-deriving keyframes by parsing every packet on each save — keep an index instead.

## Tests

1. Push 100 GOPs of 60 packets at 1 KB → assert bytes and span count.
2. Set `max_bytes` to 10 GOPs → assert exactly 10 remain and the first is a keyframe.
3. Snapshot, then push 5 more GOPs (evicting the snapshot's first span) → assert the snapshot
   is unchanged and still muxable.
4. Fuzz 10,000 random push/evict/snapshot ops → invariants: front is keyframe, spans ordered,
   `sum(packet bytes) == bytes`.
