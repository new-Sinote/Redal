# COM, WinRT and HRESULT safety in Rust

## Initialization

| API family | Initialize | Uninitialize | Apartment |
| --- | --- | --- | --- |
| Win32 COM (`CoCreateInstance`, WASAPI, DXGI, MF) | `CoInitializeEx(None, COINIT_MULTITHREADED)` | `CoUninitialize` | MTA |
| WinRT (`Windows.Graphics.Capture`, `RoGetActivationFactory`) | `RoInitialize(RO_INIT_MULTITHREADED)` | `RoUninitialize` | MTA |

- `S_FALSE` from `CoInitializeEx` means "already initialized on this thread" — you **still**
  must call `CoUninitialize` to balance it.
- `RPC_E_CHANGED_MODE` means the thread is already in the other apartment. Do not force it;
  move the work to a thread you control.
- In the `windows` crate, `windows::core::initialize_mta()` / `initialize_sta()` return an
  RAII guard — keep it alive for the thread's lifetime.
- Never marshal a `GraphicsCaptureItem`, `IAudioClient` or `IMFTransform` created on an STA
  thread into your MTA worker pool. Create each object on the thread that will use it, or
  explicitly marshal it.

The recorder has exactly four worker threads, each initialized MTA (matching
`realtime-media-pipeline/references/threading-reliability.md`):

1. capture/compose (WGC or duplication) — owns the immediate context
2. encoder (MFT events)
3. audio (WASAPI)
4. writer/muxer (clip save from a ring snapshot)

## HRESULT handling

`HRESULT` is not a boolean: `S_OK == 0`, success is `hr >= 0`, failure is `hr < 0`.
Never compare against zero only.

```rust
let hr = unsafe { SomeComCall() };
if hr.is_err() {
    return Err(MediaError::Com(hr, "CreateVideoProcessorEnumerator"));
}
```

- With the `windows` crate, APIs that can fail return `windows::core::Result<T>` and check for
  you. Prefer that. For raw FFI, wrap each call at the boundary so the rest of the crate never
  sees a bare integer.
- Include the operation name and the formatted `HRESULT` (`0x%08X`) in every error; you will
  need it.
- `S_FALSE` is success. Some APIs use it to mean "no more data" or "already initialized"; test
  `hr >= 0`, never `hr == 0`.

### HRESULTs you must handle explicitly

| Code | Where | Correct response |
| --- | --- | --- |
| `DXGI_ERROR_DEVICE_REMOVED` / `_RESET` | any D3D call | Tear down graphics stack, rebuild |
| `DXGI_ERROR_ACCESS_LOST` | duplication | Re-acquire duplication |
| `DXGI_ERROR_WAIT_TIMEOUT` | `AcquireNextFrame` | Not an error: no new frame |
| `MF_E_TRANSFORM_NEED_MORE_INPUT` | `ProcessOutput` | Feed more input |
| `MF_E_TRANSFORM_STREAM_CHANGE` | `ProcessOutput` | Renegotiate output type |
| `MF_E_INVALIDMEDIATYPE` | `SetInput/OutputType` | Probe available types |
| `MF_E_NOTACCEPTING` | `ProcessInput` | Wait for `NeedInput` |
| `AUDCLNT_E_DEVICE_INVALIDATED` | WASAPI | Recreate client on default endpoint |
| `AUDCLNT_E_UNSUPPORTED_FORMAT` | `Initialize` | Use `GetMixFormat` |
| `AUDCLNT_E_NOT_STOPPED` | `Start` twice | Ignore / state bug |
| `RPC_E_CHANGED_MODE` | init | Wrong apartment; move work |
| `REGDB_E_CLASSNOTREG` | activation | Component missing on this OS |
| `E_ACCESSDENIED` | capture/WGC | Integrity level or protected content |

## Ownership and lifetimes

- COM pointers are reference counted. In the `windows` crate they are `Clone`, `Default`
  representable as null, and **not** `Send`/`Sync`. If a type must cross threads, either keep
  the pointer on one thread, or wrap in a small `struct SendPtr(NonNull<...>)` with an explicit
  `unsafe impl Send` **and** a documented invariant that the object's apartment rules permit it.
  Never add `unsafe impl Send` just to satisfy the compiler.
- Release order is reverse of acquisition on teardown, and every early-return path must release.
  Rust's `Drop` does this for you — do not `mem::forget` a COM pointer.
- `CoTaskMemFree` for buffers allocated by APIs (`GetMixFormat`, `GetDevicePeriod` variants,
  `PropVariantClear` for PROPVARIANTs). The `windows` crate wraps many; for raw pointers, free
  exactly once.
- Do not hold a lock across a COM call that can call back into you. WGC's `FrameArrived` and
  MFT events are callbacks; a `Mutex` held while calling into them deadlocks.

## Callbacks in Rust

- WGC `FrameArrived` handler: implement the typed delegate (`TypedEventHandler`) with
  `windows::core::implement!`; keep the delegate object alive (store it) or it is dropped and
  events stop.
- WASAPI `IActivateAudioInterfaceCompletionHandler` (process loopback): same rule.
- MF event callbacks: prefer a polling/event thread over callbacks.

## Safe wrapper pattern

```rust
pub struct Encoder {
    transform: IMFTransform,   // not Send
    transform_ptr: SendPtr,    // used only to move ownership to the encoder thread once
}

// SAFETY: the MFT is created on, and only ever used from, the encoder thread. `transform_ptr`
// is not dereferenced after the move; all calls happen on that thread.
unsafe impl Send for Encoder {}
```

The invariant goes in the comment, not only in the commit message. If you cannot state it
precisely, the type is not safe to send.

## Error taxonomy

Define one crate-level error enum and map at the boundary:

```rust
pub enum MediaError {
    Unsupported(&'static str),        // OS too old, no hardware encoder
    Com(HRESULT, &'static str),       // unexpected COM failure
    DeviceLost,                       // recoverable, triggers rebuild
    FormatChanged,                    // recoverable, triggers renegotiation
    Timeout(&'static str),            // no data; usually not fatal
    AudioGap,                         // discontinuity; pad
    Io(std::io::Error),
}
```

Rules: `DeviceLost` and `FormatChanged` are control flow, not failures. `Timeout` is normal
during screen idle. Only `Unsupported` and unrecovered `Com` should surface to the user as a
broken recorder.

## Verification

- [ ] No `unwrap()` on any COM call.
- [ ] Every thread that touches COM/WinRT initializes the apartment once and balances it.
- [ ] Valgrind-style leak check unavailable on Windows — instead run a 10-minute session and
      watch handle/commit counts (`Get-Process`), which must plateau.
- [ ] Deliberately call a COM API from the wrong apartment in a test and confirm a typed error,
      not a crash.
