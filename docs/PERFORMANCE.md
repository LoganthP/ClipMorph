# Performance

Measured on 24 December 2026 with the release build, on a 2-core cloud machine (Intel Xeon, 2.6 GHz, no GPU, Ubuntu 24.04). Nothing here is estimated. Windows figures don't exist yet.

## Whole app

| | |
|---|---|
| Process start to interface ready, vault open (5 runs) | 353–391 ms |
| Copy in another app to visible in the list | 122 ms median (the test looks every 100 ms) |
| Idle memory, ClipMorph process | 110 MB |
| Idle memory, WebKitGTK helper processes | 163 MB |
| Idle CPU with monitoring on, all processes | 0.13% of one core |

## Engine, by history size

Median / 95th percentile in milliseconds unless a unit is shown.

| | 1,000 clips | 10,000 clips | 50,000 clips |
|---|---|---|---|
| Capture (last 500) | 0.51 / 1.10 | 0.55 / 1.22 | 0.64 / 1.52 |
| Open vault | 3.0 ms | 17.2 ms | 72.8 ms |
| Vault size | 1.7 MB | 15.1 MB | 76.2 MB |
| Search, newest page | 0.44 / 0.52 | 0.45 / 0.58 | 0.46 / 0.51 |
| Search, page at the end | 0.49 / 0.68 | 0.56 / 0.61 | 0.90 / 1.11 |
| Search, one common word | 7.89 / 9.15 | 13.76 / 15.27 | 28.37 / 31.26 |
| Search, two words | 11.21 / 12.36 | 16.18 / 17.09 | 31.60 / 36.15 |
| Search, prefix | 5.51 / 5.68 | 11.11 / 11.63 | 27.13 / 29.66 |
| Search, inside a word | 13.37 / 13.79 | 16.68 / 16.98 | 17.62 / 18.56 |
| Search, typo | 19.16 / 20.09 | 21.17 / 22.48 | 22.26 / 27.80 |
| Search, type:code + word | 5.59 / 5.79 | 11.82 / 12.27 | 26.60 / 26.88 |
| Search, no match | 0.71 / 0.75 | 0.61 / 0.69 | 0.58 / 0.66 |
| Overview | 0.10 / 0.14 | 0.14 / 0.18 | 0.26 / 0.36 |
| Similar colours | 0.32 / 0.40 | 3.22 / 3.34 | 17.13 / 17.27 |

## Images

Thumbnail, palette, perceptual hash and PNG encoding together.

| Size | ms |
|---|---|
| 1280 × 720 | 9.82 / 10.39 |
| 1920 × 1080 | 13.48 / 13.70 |
| 3840 × 2160 | 30.66 / 30.92 |

## Repeat it

```bash
cargo run --release -p clipmorph-core --example bench
python3 e2e/measure.py target/release/ClipMorph   # needs the setup described in e2e/run.py
```
