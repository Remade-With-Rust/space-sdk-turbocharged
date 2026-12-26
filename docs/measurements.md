# Measurements

This fork against the released Telemetry Viewer, sc-5.0.4.

Processor time of the whole app, all its processes together, in
milliseconds per second. Medians of mirrored rounds (six for busy flight,
four for the others), smallest and largest round in brackets, 20 frames a
second, on one Windows 11 PC with no other heavy work running. Measured on
2026-12-26.

| Situation | Released app (sc-5.0.4) | This fork | Change |
|---|---|---|---|
| Calm flight | 1,267 (1,190 to 1,329) | 236 (194 to 255) | -81% |
| Busy flight, many warnings blinking | 1,553 (1,449 to 1,670) | 1,199 (1,175 to 1,223) | -23% |
| Connected, but the game sends nothing | 697 (526 to 786) | 48 (40 to 54) | -93% |

The flights are made up. The app has not been measured with the real game
yet. In a busy flight most of the time still goes into drawing the
glowing, blinking warnings. They look the same here, but are redrawn only
when they switch on or off, not on every screen refresh.

Both apps gave their page the same data: 298 frames, 315,422 values
compared, no difference.

Work of the page alone in busy flight, for each frame, medians of three
mirrored rounds:

| | Released page | This fork |
|---|---|---|
| Changes to page elements | 966 | 59 |
| Time | 32.2 ms | 12.9 ms |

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
