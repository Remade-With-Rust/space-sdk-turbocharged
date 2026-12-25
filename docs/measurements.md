# Measurements

This fork against the released Telemetry Viewer, sc-5.0.4.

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
