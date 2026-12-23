# Rullst IoT 📡
### *"Embedded Sensor Protocols, Ed25519 OTA Gate & Edge Computing for Rust"*

> [!IMPORTANT]
> This page describes Rullst v13 (`13.1.0-rc.1`). The v12 line (`rullst-iot@12`) reached end of life on
> 16 October 2026; see the [release record](../v12.md). Use a path dependency only for checkout-local
> review. Commit `Cargo.lock` for reproducible builds.

`rullst-iot` provides high-assurance telemetry models, bare-metal `#![no_std]`
data structures and packet encoders, and a cryptographically verified
Over-The-Air (OTA) firmware update state machine.

> **Maturity: Extension** since 13.0.0-alpha.5 ([maturity
> tiers](../maturity.md#promotions-in-1300-alpha5)): optional, and supported
> for the scope this page documents. A BBC micro:bit V2 (nRF52833) passed the
> crate's encoder, OTA and counter-store checks on 2026-11-10 ([hardware
> validation](#hardware-validation-bbc-microbit-v2)). The same day the `std`
> telemetry, MQTT encoder and anomaly path ran end to end with an Arduino Uno
> sensor and a Rullst gateway and dashboard, and on 2026-11-11 two Uno boards
> sent telemetry through `rullst::iot_ingest` ([two-board
> run](#two-boards-through-rullstiot_ingest)), with no broker. Network
> transports, secure elements, flashing and bootloaders are the application's.
> Nothing has been tested against a live broker, on another board or with
> external flash. The [module status](#module-status) below separates working
> implementations from data models and contracts.

Teaching robotics? The [Robotics and IoT in the Classroom](../iot-classroom.md) guide compares boards and suggests class projects.

---

## ⚡ Capability & Lifecycle Matrix

| Subsystem | Lifecycle Status | Description |
| :--- | :---: | :--- |
| **Ed25519 OTA Manifest Gate** | 🟢 `[Implemented / Bounded]` | Verifies a domain-separated signed manifest, target, firmware length/hash, and monotonic counter. A `no_std` store trait adds durable compare-and-set coordination; its concrete persistence, flashing, bootloader handoff, and hardware validation remain external. |
| **`no_std` Telemetry Models** | 🟢 `[Implemented / Bounded]` | Allocation-conscious telemetry, digital-twin, and sensor models are available without `std` (with `alloc` and a global allocator). CI links a firmware for `thumbv7em-none-eabihf`, and the same firmware ran on a micro:bit V2; other boards and toolchains must still be validated. |
| **Protocol Frame Helpers** | 🟢 `[Implemented / Bounded]` | MQTT 5 PUBLISH, RFC 7252 CoAP base requests, Modbus CRC, I2C frame packing, BLE GATT data models, and power-policy abstractions; these are bounded packet/state helpers, not network, bus, or radio drivers. |
| **Native MQTT/CoAP Transport** | 🔵 `[Roadmap]` | Connections, TLS/DTLS, broker negotiation, acknowledgement/retransmission state, subscriptions, block-wise transfer, and interoperability. |
| **Hardware Security Module (HSM)** | 🔵 `[Roadmap]` | Native secure-element driver interfaces (ATECC608A, TPM 2.0, STSAFE). |

---

## Module status

Each module falls into one of three kinds:

- **Working**: complete for its stated, bounded scope and covered by tests.
- **Contract**: a trait your platform code implements; the crate supplies no
  implementation.
- **Model only**: data structures that hold state in memory. They drive no
  hardware, radio or network and act as placeholders for a platform adapter.

| Module | Kind | What it does | What it does not do |
| :--- | :--- | :--- | :--- |
| `ota` | Working + Contract | `OtaManager` verifies an Ed25519 signature over a domain-separated manifest that binds target, version, rollback counter, firmware length and SHA-256, then names the inactive A/B partition. `RollbackCounterStore` is the contract for durable compare-and-set of the counter. | No download, flash writes, bootloader handoff or concrete counter storage. The deprecated `new`, `verify_signature` and `commit_update`, which always failed, were removed in 13.0.0-alpha.6. |
| `mqtt` | Working (encoder) | `MqttPublish` encodes one MQTT 5 PUBLISH packet: QoS 0/1/2, retain, DUP, topic validation and a 1 MiB ceiling. | No CONNECT, SUBSCRIBE, acknowledgement state, socket, TLS or retry. |
| `coap` | Working (encoder) | `CoapRequest` encodes an RFC 7252 GET/POST/PUT/DELETE request with Uri-Path and Content-Format options under a 1152-byte ceiling. | No UDP/DTLS, retransmission, block-wise transfer or response decoding. |
| `modbus` | Working (narrow) | Modbus CRC-16 and a Read Holding Registers (`0x03`) RTU request frame. | No response parsing and no write-request builder (`WriteSingleRegister` is only an enum value). It does not check the protocol's register-count limit and has no serial or TCP transport. |
| `i2c` | Working (narrow) | Builds the byte layout of a register-read transaction, rejecting reserved or non-7-bit addresses and reads above 8,192 bytes. | No bus access. |
| `anomaly` | Working | Classifies a reading against a fixed mean and tolerance (normal, warning beyond 1×, critical beyond 2×); non-finite values fail closed as critical. `AnomalyState` displays as `normal`/`warning`/`critical anomaly` and serializes as `"normal"`/`"warning"`/`"critical_anomaly"`; `AnomalyDetector` is `Clone`, `Copy`, `Debug` and `PartialEq`. | No learned baseline or time-series analysis. |
| `twin` | Working (in memory) | `DigitalTwin` stores readings, returns the latest per metric and serializes a JSON snapshot, refusing non-finite values. | No synchronization or transport. It keeps every ingested reading, so trim `readings` on long-running hosts. |
| `ui` | Working | Renders an HTML-escaped sensor snapshot card as `IotHtml`, the reading with at most two decimals (scientific notation outside 0.01 to 10^9, `n/a` when not finite). Insert it into a Rullst view with `Markup::from_trusted(card.into_string())`; `rullst-iot` does not depend on the web runtime. | No live updates or connectivity status. |
| `power` | Working (policy) | Recommends a power mode and harvester state from hard-coded millivolt thresholds. | Does not control sleep, wake, charging or solar hardware. |
| `mesh` | Model only | In-memory node list; `best_relay` picks the online node with the strongest recorded RSSI. | No discovery, routing, failure detection or mesh transport. |
| `ble` | Model only | GATT service and characteristic structs. | No radio and no GATT server. |
| `gpio` | Model only | In-memory pin mode and state. | No register or pin access. |

`SensorTelemetry` (crate root) is the shared telemetry data model. Its
`timestamp` is whole UNIX seconds, the resolution of the boards' real-time
clocks; its four fields and their JSON names stay fixed for 13.x, so a reading
that needs finer time carries it in the application's own payload type. The `ota`,
`modbus` and `anomaly` modules also have fuzz targets, and CI builds the crate
for Cortex-M and RISC-V targets. Those builds are compile evidence, not hardware
tests.

### Transports and hardware: use maintained ecosystem crates

For anything that touches a network, bus or radio, use a mature ecosystem crate
and pass Rullst's models or encoded bytes to it. Some starting points:

- **MQTT on a host or gateway with `std`:** [`rumqttc`](https://crates.io/crates/rumqttc).
  A full client encodes packets itself, so give it the topic and a serialized
  `SensorTelemetry` payload. Use `MqttPublish` only when you own the socket and
  need the raw PUBLISH bytes.
- **Async embedded firmware:** [Embassy](https://embassy.dev/) for executors,
  timers and networking (`embassy-net`).
- **GPIO, I2C and SPI drivers:** the [`embedded-hal`](https://crates.io/crates/embedded-hal)
  traits with your chip's HAL. A HAL's `write_read` takes the address and
  register directly, so `I2cHelper` frames are mostly useful for logging, tests
  and adapters that expect a raw byte layout.
- **Modbus RTU/TCP on a host:** [`tokio-modbus`](https://crates.io/crates/tokio-modbus).
- **BLE from a desktop or gateway:** [`btleplug`](https://crates.io/crates/btleplug).

Rullst ships no adapter for these crates and does not test them together with
`rullst-iot`. They are suggestions; check each one against your target and
security requirements. Embassy integration (roadmap milestone M25) has not
started.

---

## 🛡️ Over-The-Air (OTA) Firmware Verification

The `OtaManager` enforces a **fail-closed eligibility gate**: its state machine does not produce an `OtaCommit` receipt before strict Ed25519 verification of the signed manifest. The `RollbackCounterStore` path also requires an exact, strictly increasing compare-and-set. The receipt selects the intended inactive partition; platform code must still flash, verify, implement durable storage, configure the bootloader, and recover safely from power loss.

> **Changed in 13.0.0-alpha.5.** `OtaManager`'s state is read with the
> methods `current_partition()`, `status()` and `firmware_version()`; the
> fields of those names are private, so only verification and commit change
> them. Code that assigned `current_partition` calls
> `with_running_partition(bank)` instead. `rullst-iot` was
> [Experimental](../maturity.md) until this release, which allowed this
> break; the migration guide lists it.

### The Cryptographic Invariant

```text
[Signed Firmware Manifest]
├── Target Hardware ID: "stm32-sensor-node-v1"
├── Version String:     "2.4.0"
├── Rollback Counter:   12  (Must be strictly > current committed counter)
├── Firmware Length:    131072 bytes
└── Firmware SHA-256:   [32 bytes hash]
                     │
                     ▼
       [Ed25519 Strict Signature Check]
                     │
           ┌─────────┴─────────┐
        Passed               Failed
           │                   │
  [Ready to Commit]     [Revert & Reject]
```

### Usage Example

A device receives the manifest and its signature first, then the image in
chunks. It builds the manifest from those fields, so it hashes the image only
once, while verifying it, and never needs it as one slice in memory:

```rust
use rullst_iot::{
    BootPartition, OtaCommit, OtaError, OtaManager, OtaManifest, RollbackCounterStore,
};

fn process_incoming_ota<'c, S: RollbackCounterStore>(
    manifest_bytes: &[u8],
    signature_bytes: &[u8],
    image_chunks: impl IntoIterator<Item = &'c [u8]>,
    provisioned_public_key: [u8; 32],
    counter_store: &mut S,
    running_partition: BootPartition,
) -> Result<OtaCommit, OtaError> {
    // 1. Parse the exact bytes the publisher signed (`signing_bytes()`), or
    //    build the manifest from its fields with `OtaManifest::new`.
    let manifest = OtaManifest::from_signing_bytes(manifest_bytes)?;

    // 2. Load the last committed counter from the platform adapter
    //    and the bank the platform bootloader started
    let mut manager = OtaManager::new_with_running_partition(
        "esp32-sensor-node",
        "1.9.0",
        running_partition,
        provisioned_public_key,
        counter_store,
    )?;

    // 3. Target, anti-rollback state and the Ed25519 signature are checked
    //    before any image byte.
    let mut verifier = manager.begin_update(&manifest, signature_bytes)?;

    // 4. Hash the image as it is in the inactive bank, chunk by chunk (read
    //    it back after writing), so the digest covers what will boot.
    for chunk in image_chunks {
        verifier.update(chunk)?;
    }
    verifier.finish()?; // length and SHA-256 digest
    let target_partition = manager.verified_target_partition()?;

    // 5. Durable CAS succeeds before local state changes. Coordinate the
    // receipt with the platform bootloader after this call.
    let receipt = manager.commit_verified_update_with_store(counter_store)?;
    debug_assert_eq!(receipt.target_partition(), target_partition);
    Ok(receipt)
}
```

`begin_update` checks, cheapest first, the target, the rollback counter, the
signature encoding and the signature, so an unauthenticated manifest is
refused before the download starts. The returned `OtaImageVerifier` refuses a
chunk that would pass the signed length before hashing it, and stays failed
after any error. While it exists the manager is `Downloading`; dropping it
unfinished leaves the manager `Failed` with no pending update. An image held
as one slice, for example in memory-mapped internal flash, can use
`manager.verify_update(&manifest, image, signature)`, which runs the same
checks. `OtaManifest::from_firmware` hashes the image and is meant for the
publisher. All of this is new in 13.0.0-alpha.5.

`verified_target_partition` and the receipt always name the bank opposite
`current_partition()`. The v13 `new_with_running_partition` constructor takes
the bank the bootloader started; `new_with_counter_store` and
`new_with_trusted_key` assume `PartitionA`, so with them platform code calls
`with_running_partition(bank)` (13.0.0-alpha.5) before verifying an update,
which also discards an update verified for the other bank. Committing does
not change `current_partition()`; until the platform reboots, a further
update verified in the same process targets the same inactive bank.

The store contract requires power-loss-safe persistence before returning
success. If a store reports a failure after committing, for example because an
acknowledgement was lost, a retry of that same manifest completes the commit
once the store reports, and a fresh `load` confirms, exactly its counter. A
stale manager, or a different image with the same counter, still receives the
conflict. When two managers share a store and publish two images with one
counter, only a store that records the committed manifest (13.1, below) can
refuse the retry of the one that was not committed; a store with the counter
alone completes it. The framework tests
restart/replay, transient retry, corruption and stale-writer conflict at the
adapter boundary, but those tests do not certify a particular flash, secure
element or board.

A power loss after the durable counter advances and before the bootloader
selects the new bank leaves the old firmware running with the new counter, so
`begin_update` refuses the update already in the inactive bank. To finish it
(13.1), the store must record the committed manifest with the counter, in the
same power-loss-safe transition: implement `compare_and_set_with_manifest`
(the counters and the SHA-256 of the signing bytes) and
`load_committed_manifest`. When the platform finds after a start that the bank
of the last commit was not the one started, it keeps or fetches the same
manifest and signature and reads the image back:

```rust,ignore
let mut verifier = manager.resume_committed_update(&manifest, signature, counter_store)?;
for chunk in inactive_bank_chunks {
    verifier.update(chunk)?;
}
verifier.finish()?;
// No second counter transition; then switch the bootloader to its bank.
let receipt = manager.commit_verified_update_with_store(counter_store)?;
```

The target, signature, length and image digest are checked again, and only the
exact manifest committed last is accepted. A store with the two required
methods only works as in 13.0: the device then needs a newer signed update.

### Signing firmware with the CLI

`cargo rullst iot:keygen` and `cargo rullst iot:sign` (since 13.0.0-alpha.5,
Extension tier like this crate) produce what the example above receives. On the publisher's
machine:

```console
cargo rullst iot:keygen --out keys/ota.key
cargo rullst iot:sign --key keys/ota.key --image firmware.bin \
  --target esp32-sensor-node --version 2.0.0 --counter 15
```

`iot:keygen` writes the secret key (mode `0600`, never printed) and its public
key as `keys/ota.key.pub.rs` (a `pub const OTA_PUBLIC_KEY: [u8; 32]`),
`keys/ota.key.pub.bin` and `keys/ota.key.pub` (hexadecimal). Build the public
key into the device, for example with `include!("ota.key.pub.rs")`, and keep
the secret key on the publisher's side only. `iot:sign` writes
`firmware.bin.manifest`, the canonical bytes `OtaManifest::from_signing_bytes`
parses, and `firmware.bin.manifest.sig`, the 64-byte signature for
`begin_update`. The command builds them with this crate's own encoding and,
before writing, verifies them with `OtaManager::begin_update` and the image,
as a device does; `--json` prints a summary for a release pipeline. The
[CLI reference](../cli_reference.md#cargo-rullst-iotsign)
lists every check.

---

## 🔌 Embedded Bare-Metal Telemetry (`#![no_std]`)

`rullst-iot` exposes a `no_std` model layer intended for constrained microcontrollers. Compatibility is feature-, target-, allocator-, and toolchain-dependent and must be confirmed for the actual board.

Depend on it with `default-features = false`. The crate uses `alloc`, so the
firmware must provide a `#[global_allocator]` (for example
[`embedded-alloc`](https://crates.io/crates/embedded-alloc)) as well as its own
panic handler. The heap it needs is small: the encoders allocate their output
(a packet is a second copy of its payload) and OTA verification allocates the
manifest's signing bytes; the micro:bit run peaked at 1,153 bytes. When the
allocator refuses a buffer, `MqttPublish::encode`, `CoapRequest::encode` and
`path_segment` return `AllocationFailed`, and `OtaManifest::signing_bytes` and
`OtaManager::verify_update` return `OtaError::AllocationFailed`, instead of
aborting. Reserve about 8 KiB of stack for `begin_update` or `verify_update`
(the Ed25519 verification) and about 2.6 KiB for building an `OtaManager`
(decompressing the public key), plus your own frames:

```rust
use rullst_iot::SensorTelemetry;

fn sample_reading() -> SensorTelemetry {
    SensorTelemetry::new(
        "node-1",
        "temperature_celsius",
        24.5,
        1_724_500_000,
    )
}
```

### MQTT and CoAP packet boundaries

```rust
use rullst_iot::{
    CoapMessageType, CoapMethod, CoapRequest, MqttPublish, MqttQos,
};

let publish = MqttPublish::reliable(
    "nodes/node-1/temperature",
    b"24.5".to_vec(),
    MqttQos::AtLeastOnce,
    7,
)?
.encode()?;

let request = CoapRequest::new(
    CoapMessageType::Confirmable,
    CoapMethod::Post,
    42,
    [0x01, 0x02],
)?
.path_segment("telemetry")?
.content_format(50)
.payload(br#"{"temperature":24.5}"#.to_vec())?
.encode()?;

# Ok::<(), Box<dyn std::error::Error>>(())
```

These helpers follow the local [OASIS MQTT 5 PUBLISH](https://docs.oasis-open.org/mqtt/mqtt/v5.0/mqtt-v5.0.html)
and [RFC 7252 CoAP](https://www.rfc-editor.org/rfc/rfc7252.html) packet shapes.
They deliberately stop before any socket or session state; the transport owns
security, identity, timing, correlation, retry and peer interoperability.

---

## Hardware validation (BBC micro:bit V2)

On 2026-11-21 a BBC micro:bit V2 (nRF52833, Cortex-M4F at 64 MHz, 128 KiB
RAM, 512 KiB flash) ran a firmware built on the 13.0.0-rc.1 candidate's
`rullst-iot` (`ed25519-dalek` 3) with
`default-features = false`, `embedded-alloc` and a 32 KiB heap, on Rust 1.100.0
at `opt-level = 3` with LTO (the firmware is
[`.github/fixtures/iot-microbit-v2`](https://github.com/Rullst/Rullst/tree/main/.github/fixtures/iot-microbit-v2);
the results below are the maintainer's record of the run, and no serial log is
committed). Its checks ran twice per boot, on every boot,
with no failure:

| Group | Checks | What ran on the device |
| :--- | :---: | :--- |
| Telemetry and frames | 12 | `SensorTelemetry` and `DigitalTwin` JSON written and read back, Modbus RTU frame and CRC, I2C read frame; non-finite readings and malformed JSON rejected |
| MQTT 5 PUBLISH | 6 | QoS 0/1/2, RETAIN, DUP and a two-byte Remaining Length; wildcard topics, packet identifier 0 and DUP on QoS 0 rejected |
| CoAP | 8 | CON/NON GET, POST, PUT and DELETE with extended option lengths and a two-byte Content-Format; oversized tokens, segments and payloads, and `..`, rejected |
| Anomaly detector | 2 | A 12-sample series, including NaN and infinity, and invalid configurations |
| Signed OTA | 19 | Valid update verified and committed through a store; tampered image, signature or version, truncated image, short signature, wrong key, wrong target, lower or equal rollback counter and a weak key rejected; partition selection from bank A and B |
| Streaming OTA | 7 | Manifest built from received fields and parsed from the host's signing bytes; the 32 KiB image verified in eight 4 KiB chunks and committed; a bad signature refused before the first chunk, a tampered chunk and a ninth chunk rejected |
| Rollback-counter store | 9 | Compare-and-set success, stale expected value, non-increasing value, two managers committing from one store, replay after restart, a lost acknowledgement completed on retry, an unavailable store |
| Allocation failure | 2 | A packet larger than the free heap returns `AllocationFailed`, and the next one encodes |

The MQTT, CoAP, JSON, Modbus, I2C, SHA-256 and signing-byte output was
byte-identical to the `std` build on the host. Measured with the DWT cycle
counter (cross-checked against a 1 MHz timer):

| Operation | Time |
| :--- | ---: |
| SHA-256 of a 32 KiB image (`OtaManifest::from_firmware`) | 26.0 ms |
| `OtaManifest::new` / `from_signing_bytes` (no hashing) | under 0.03 ms |
| `begin_update` (target, counter, Ed25519 signature) | 36.6 ms |
| `OtaImageVerifier::update`, one 4 KiB chunk | 3.2 ms |
| Streamed 32 KiB image: `begin_update`, 8 chunks, `finish` | 62.6 ms |
| `verify_update`, 32 KiB slice | 62.6 ms |
| `MqttPublish` / `CoapRequest` encode, about 40 bytes | under 0.1 ms |
| Rejection before the signature (wrong target, malformed signature) | under 0.01 ms |

An earlier build of the same checks at `opt-level = "z"` verified the 32 KiB
image in 83.3 ms and the Ed25519 signature alone in 53.3 ms. The whole test
firmware, including the test harness, a 32 KiB test image and the expected
vectors, used about 269 KB of flash (269,044 bytes of text). The heap peaked at 1,153 bytes; OTA
verification itself needed 143 (159 streamed). Peak stack depth:

| Call | Stack |
| :--- | ---: |
| `OtaManager::verify_update` (32 KiB slice) | 8,168 B |
| `begin_update`, eight 4 KiB `update` calls and `finish` | 7,656 B |
| `OtaManager::new_with_running_partition` | 2,552 B |
| `serde_json::from_slice::<SensorTelemetry>` | 492 B |
| `OtaManifest::from_firmware` | 400 B |
| `commit_verified_update_with_store` | 360 B |
| MQTT / CoAP encode | 180 B / 196 B |

**Faster verification.** `rullst-iot` uses `ed25519-dalek` without its
precomputed tables. An application can enable them through Cargo feature
unification by adding
`ed25519-dalek = { version = "3", default-features = false, features = ["fast"] }`
to its own dependencies; the major must be the one `rullst-iot` uses (3 since
13.0.0-alpha.6), or Cargo builds a second copy and the tables stay off. On the
micro:bit this made verification about 7% faster (34.2 ms and 59.8 ms), its
stack 1.6 KiB smaller (6,144 B) and the firmware 7.5 KiB larger.

The measurements above were taken on 2026-11-21 with `ed25519-dalek` 3
(`curve25519-dalek` 5), which 13.0.0-alpha.6 adopted: on each of two boots the
65 checks in the table passed with no failure (128 results per boot: the 63
regular checks twice and the 2 allocation checks once). With
`ed25519-dalek` 2.2 (13.0.0-alpha.5, 2026-11-10) the times were within 0.2 ms
and the stack depths within 50 bytes; the firmware is about 3 KB larger with 3,
and its signatures and expected vectors are byte-identical. The precomputed
tables' figures above were measured with 2.2. 13.0.0-rc.1 removed two signed
OTA checks with the `experimental-simulators` fixtures they used.

**Streamed and hashed once.** With the manifest built by `OtaManifest::new`
or `from_signing_bytes`, the device hashes the image once, inside the
verifier, and holds only one chunk at a time: the streamed run above never
had the image as a slice. Building it with `OtaManifest::from_firmware`
instead would add a second pass (26 ms per 32 KiB).

**Not validated:** MQTT or CoAP transports, TLS/DTLS or a broker; other
boards and architectures (ESP32, RISC-V, Cortex-M0); an image read from real
external flash or a network (the run streamed it from internal flash); a
persistent rollback-counter store (the run used one in RAM), flashing,
bootloader handoff and power loss.

### Host end-to-end run (Arduino Uno and a Rullst gateway)

Also on 2026-11-10, the `std` build ran end to end on a host: readings from an
Arduino Uno sensor were turned into `SensorTelemetry`, encoded with
`MqttPublish` and classified with `AnomalyDetector` by a Rullst gateway, which
showed them on a dashboard. No broker was involved, so this does not validate
MQTT delivery, a broker or the network. It is what led to `AnomalyState`'s
`Display` and serde support, `AnomalyDetector`'s derives and the bounded
reading format of `IotHtml`.

### CLI-signed update on the board

Also on 2026-11-10, `cargo rullst iot:keygen` and `iot:sign` signed a 40,000-byte
test image on the host (target `microbit-v2`, version `2.0.0`, counter 7). The
firmware embedded the 95-byte manifest, the 64-byte signature and the public
key as the CLI wrote them, and the board parsed the manifest with
`OtaManifest::from_signing_bytes`, verified the image in 4 KiB chunks through
`OtaManager::begin_update` (71.2 ms) and rejected a copy with one image byte
changed (`FirmwareHashMismatch`), a manifest with one version byte changed and
a manager trusting another key (both `SignatureInvalid`), on two boots. The
fixture repeats this when built with `RULLST_IOT_SIGNED_DIR` (see its
`src/main.rs`).

The firmware is in the repository at
[`.github/fixtures/iot-microbit-v2`](https://github.com/Rullst/Rullst/tree/main/.github/fixtures/iot-microbit-v2).
CI builds it for `thumbv7em-none-eabihf` and reports its size, so a `no_std`
regression fails the build; its `src/main.rs` says how to flash it and read
the results from the board's USB serial port.

### Two boards through `rullst::iot_ingest`

On 2026-11-11 two Arduino Uno boards, each flashed with the sketch of
[`examples/iot-gateway`](https://github.com/Rullst/Rullst/tree/main/examples/iot-gateway)
under its own device id, streamed readings at the same time. One gateway
process per board read its USB serial port and posted the readings with that
board's token to a server running the receiver
[below](#receiving-telemetry-on-the-server-rullstiot_ingest) with
`RULLST_ENV=production`; the device registry was the example's ORM table with
a Nexus page, and a dashboard in headless Chrome showed both boards. The
server accepted 204 posts, with no CSP violation or console error. A minute
in, one board was revoked: all 86 later posts from its gateway were refused
with `401`, the other board kept sending, and the dashboard showed the revoked
board's readings frozen. Neither the tokens nor their digests appeared on the
Nexus page. No broker or radio was involved: the boards reached their
gateways over USB serial.

---

## Receiving telemetry on the server (`rullst::iot_ingest`)

`rullst-iot` has no network code. On the server, the `rullst` facade's
`iot-ingest` feature adds `rullst::iot_ingest` (since 13.0.0-alpha.5, Extension
tier like this crate):
a `TelemetryReceiver` that accepts `SensorTelemetry` JSON from devices, each
authenticated by its own bearer token, and publishes every accepted request
to a realtime channel for a dashboard, a queue worker or a database writer.

```rust,no_run
use std::sync::Arc;
use rullst::iot_ingest::{MemoryDeviceDirectory, TelemetryReceiver, TelemetryReceiverConfig};
use rullst::realtime::BroadcastManager;
use rullst::security::MachineEndpointPolicy;

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let devices = MemoryDeviceDirectory::new();
let token = devices.register("uno-a", "Greenhouse Uno")?; // shown once
# let _ = token;
let channels = Arc::new(BroadcastManager::new());
let receiver = TelemetryReceiver::new(devices, Arc::clone(&channels), TelemetryReceiverConfig::new());
let policy = MachineEndpointPolicy::new(vec![receiver.machine_endpoint("/iot/telemetry")?])?;
rullst::Server::new(receiver.routes("/iot/telemetry"))
    .with_machine_endpoints(policy)
    .run(3000)
    .await?;
# Ok(())
# }
```

A device (or a gateway speaking for it) sends `POST /iot/telemetry` with
`Authorization: Bearer <token>`, `Content-Type: application/json` and,
optionally, `X-Rullst-Firmware`. The answer is `202` with
`{"accepted": n}`, or an `IngestError`: `401` without a valid, unrevoked
token, `403` when a reading names another device, `413`, `415`, `400` or `422`
for oversized, non-JSON, malformed or invalid readings, and `429` with
`Retry-After` beyond the device's rate. One receiver keeps rate state for
10,000 devices per window (one minute by default); a further device also gets
`429` until a window ends, so for a larger fleet set
`TelemetryReceiverConfig::with_max_tracked_devices` (13.1, up to 100,000)
above the number of devices that report within one window. Subscribers of `iot.telemetry`
receive each request as a JSON `TelemetryBatch`.

The registry behind the receiver is a `DeviceDirectory`. Keep it in the
application's database by implementing the trait over your own table:
[`examples/iot-gateway`](https://github.com/Rullst/Rullst/tree/main/examples/iot-gateway)
does it with an ORM model, a migration, register/revoke commands and a Nexus
page, and runs two Arduino Uno boards through per-board serial gateways to a
live SSE dashboard.

## 🔬 No HSM, post-quantum or simulator types

`rullst-iot` has no HSM, post-quantum or MQTT client types, and no simulators.
Up to 13.0.0-alpha.6 the `experimental-simulators` feature exposed
`SimulatedHsmDevice`, `SimulatedPqcFixture` and `SimulatedMqttPayloadFormatter`,
which only hashed bytes or formatted a number; 13.0.0-rc.1 removed the feature
and the types, and Cargo now refuses the feature. A test that used them keeps
its own fixture, for example a SHA-256 of a fixed seed (`sha2::Sha256::digest`)
or `telemetry.value.to_string()`; `cargo rullst upgrade` reports the feature
and the type names (`V13-IOT-SIMULATORS-REMOVED`).
