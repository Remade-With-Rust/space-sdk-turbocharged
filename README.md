# Space SDK Turbocharged

> Goal: This repo is managed until CIG introduces these optimizations into the official SDK.

It shows live flight data from Star Citizen on your PC. It is a fork of the
[Star Citizen SDK](https://github.com/cig-oss/starcitizen-sdk). Same
readings, same look, much less work for your PC. We will maintain it
until our changes are part of the official SDK.

This project is unofficial and independent. It is neither endorsed nor
supported by Roberts Space Industries or Cloud Imperium Games.

## How much faster

Processor time of the whole app, compared with the released viewer:

| Situation | Less processor time |
|---|---|
| Calm flight | 81% |
| Busy flight, warnings blinking | 23% |
| Connected, but no data arriving | 93% |

Measured with made-up flights on one Windows PC, not yet with the real
game. All numbers and how we got them:
[measurements](docs/measurements.md).

## Use it

You need Windows 10 or 11.

1. Build the viewer: [step by step](docs/telemetry-viewer.md#build-the-viewer).
2. Turn on telemetry in the game:
   [how to](docs/telemetry-service.md#turn-on-the-telemetry-service).
3. In the game, go to **Options > Comms, FOIP, VR & Head Tracking** and
   click **Game Telemetry Passphrase** to copy it.
4. Start the viewer, paste the passphrase and connect.

The viewer talks only to the address you enter.

## What we changed

- The page asks for data once per update, not on every screen refresh.
- Only what changed is drawn again. Panels you can't see rest.
- Readings are kept until they change instead of being made anew.
- The memory allocator is [rusty_alloc](https://crates.io/crates/rusty_alloc-api),
  written in Rust.
- Events are no longer lost when an update is skipped.
- Name and icon are our own.

## For developers

The Rust crates, the schemas and the docs of the original are all here:
[crates](docs/rust-crates.md), [telemetry service](docs/telemetry-service.md),
[schemas](SCHEMAS.md), [viewer](docs/telemetry-viewer.md).

## License

Free, and for non-commercial Star Citizen projects only, under the Star
Citizen Developer Terms: see [LICENSE](LICENSE). If you make your own
version, give it a new name and mark it as unofficial.
