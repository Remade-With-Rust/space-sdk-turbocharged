# SDK Turbocharged

A faster, unofficial fork of the Star Citizen SDK and its telemetry
viewer. It shows the same readings and does the same job with less work.

This project is unofficial and independent. It is neither endorsed nor
supported by Roberts Space Industries or Cloud Imperium Games.

It is free, and for Star Citizen only: see [LICENSE](LICENSE).

## What is different from the original

Based on release sc-5.0.4 of
[cig-oss/starcitizen-sdk](https://github.com/cig-oss/starcitizen-sdk).

- **Crates:** frames are decoded from one slice, and catalog numbers are
  printed with whole-number arithmetic. The texts are the same.
- **Viewer backend:** readings are written straight to JSON and kept
  until their value changes. Events of a skipped frame are no longer lost.
- **Viewer page:** one request per frame instead of one per screen
  refresh, panels out of view refresh once a second, gauges and charts
  redraw only what changed, and the endless animations move in steps.
- **Name and icon:** our own. CIG's icon is not in this repository.

## Measured

Processor time of the whole app, all its processes together, in
milliseconds per second. Medians of four mirrored rounds, smallest and
largest round in brackets, 20 frames a second, on one Windows 11 PC that
was also doing other work.

| Situation | Released app (sc-5.0.4) | This fork, without `rusty_alloc` | Change |
|---|---|---|---|
| Calm flight | 1,378 (1,290 to 1,506) | 624 (527 to 691) | -55% |
| Busy flight, many warnings blinking | 1,666 (1,601 to 1,734) | 1,542 (1,479 to 1,598) | -7% |
| Connected, but the game sends nothing | 1,069 (936 to 1,172) | 78 (72 to 82) | -93% |

The flights are made up. The app has not been measured with the real game
yet. In a busy flight most of the time goes into drawing the glowing,
blinking warnings, which this fork leaves as they are.

Both apps gave their page the same data: 367 frames of two flights,
every value compared, no difference.

Work of the Rust part alone, for each frame:

| Situation | Released code | This fork | Change | This fork, time with `rusty_alloc` |
|---|---|---|---|---|
| Calm flight | 678,499 instructions | 176,286 | -74% | about 10 to 16% less again |
| Busy flight | 671,439 instructions | 190,330 | -72% | about 12 to 17% less again |
| On foot | 144,115 instructions | 68,094 | -53% | about 4 to 13% less again |
| Main menu | 31,837 instructions | 31,475 | -1% | not measured |

The allocator `rusty_alloc` is on by default. Its gain is real but too
small to see in the whole app, and it takes about 8 MB more memory. Build
with `--no-default-features --features custom-protocol` to leave it out.
`rusty_json_turbo` was tried as well and left out: it showed no reliable
gain here, because the readings no longer pass through `serde_json`.

## Contents

| Path | Contents |
|---|---|
| `tools/telemetry-viewer/` | Source code of the Telemetry Viewer (Tauri 2, Rust and TypeScript). |
| `crates/sc-telemetry-proto/proto/` | Protocol Buffers schemas of the game telemetry service. |
| `crates/` | Rust crates: generated types (`sc-telemetry-proto`), client (`sc-telemetry-client`), mock server (`sc-telemetry-mock`) and field display definitions (`sc-field-catalog`). |
| `docs/` | Documentation of the telemetry service and the Telemetry Viewer. |
| `scripts/` | Release scripts, for example the generator of the third-party license files. |

## Quick start

1. Turn on the telemetry service in the game. See
   [Turn on the telemetry service](docs/telemetry-service.md#turn-on-the-telemetry-service).
2. Start the game and load into the universe.
3. In the game, copy the telemetry passphrase: click **Game Telemetry
   Passphrase** in **Options > Comms, FOIP, VR & Head Tracking**.
4. Build and run the viewer. See
   [Build the viewer](docs/telemetry-viewer.md#build-the-viewer).
5. Paste the passphrase and connect to the default address,
   `127.0.0.1:2942`.

## Documentation

- [Telemetry service](docs/telemetry-service.md): how the game sends
  telemetry, the gRPC API, and how to write your own client.
- [Rust crates](docs/rust-crates.md): how to use the SDK crates in your
  own Rust project, and how to test without the game.
- [Telemetry Viewer](docs/telemetry-viewer.md): how to use and build
  the viewer.
- [Telemetry schemas](SCHEMAS.md): schema versions and compatibility.

## License

The Star Citizen SDK is source-available under the Star Citizen Developer Terms and Licence.
See [LICENSE](LICENSE). In short:

- You can use, adapt and share the SDK for free, non-commercial
  Star Citizen projects only.
- Sections 4 and 5 of the licence apply if your tool connects to the
  game: player control of each action, and player data and security.
- Mark your fork or community release as unofficial and independent.

This summary isn't the licence. Read [LICENSE](LICENSE) before you use
the SDK.

Third-party components keep their own licenses. See
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

The Telemetry Viewer executable includes third-party software. See
[NOTICE](NOTICE), [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for
the list, and [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt) for the
full license texts.

## Security

To report a vulnerability, see [SECURITY.md](SECURITY.md).

## Trademarks

Star Citizen, Squadron 42, Star Citizen SDK and related marks belong to
Cloud Imperium Games. Forks must use a different name.
See [TRADEMARKS.md](TRADEMARKS.md).

This SDK is for use with your own game client. Your use of the game is
governed by the Star Citizen Terms of Service.
