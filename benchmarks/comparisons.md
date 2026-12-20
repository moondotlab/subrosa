# Subrosa compared with Cargo

## Three projects on four platforms

Each cell gives three counts for Subrosa [`5c2eb32`](https://github.com/rebasedinc/subrosa/commit/5c2eb32818a056500e054433e73a16695352e792) against Cargo. The order is **faster / tie / slower**.
A tie means the elapsed times differed by at most 10% of Cargo's time.
Each verified pair measures one run per tool.
We excluded 12 fresh locks because the tools selected different dependency graphs.

| Workflow group | Tokio | ripgrep | Oxc | All projects |
| --- | ---: | ---: | ---: | ---: |
| Cold | 0 / 15 / 5 | 1 / 19 / 0 | 1 / 14 / 5 | 2 / 48 / 10 |
| Edits | 7 / 6 / 3 | 8 / 7 / 1 | 9 / 3 / 4 | 24 / 16 / 8 |
| Lock | 6 / 0 / 2 | 6 / 0 / 2 | 4 / 1 / 3 | 16 / 1 / 7 |
| Warm | 16 / 0 / 0 | 16 / 0 / 0 | 16 / 0 / 0 | 48 / 0 / 0 |
| **All** | 29 / 21 / 10 | 31 / 26 / 3 | 30 / 18 / 12 | 90 / 65 / 25 |

[Elapsed time ratios](studies/2026-12-17/README.md#workflow-comparisons) · [Mac timings](studies/2026-12-17/README.md#macos-arm64) · [Platform coverage](studies/2026-12-17/README.md) · [Individual timings](studies/2026-12-17/timings.csv)

## Subrosa v0.2 compared with Cargo

[Read the v0.2 phase comparisons](raw/v0.2/comparisons.md) for Linux x64, Linux Arm64, and Windows x64 at `04f0ce2`.

## Subrosa v0.1 compared with Cargo

A win takes over 10% less elapsed time than Cargo. A loss takes over 10% more. A tie falls within that band.
Each daily phase ran once. The ranking counts the ten-checkpoint replay once, using its total. It excludes comparisons between two Subrosa configurations.

| Platform | Daily workflows | Ranked phases | Wins | Ties | Losses |
| --- | --- | --- | --- | --- | --- |
| macOS Arm64 | 12/12 | 31 | 22 | 7 | 2 |
| Linux x64 | 10/12 | 29 | 17 | 11 | 1 |
| Linux Arm64 | 1/12 | 4 | 4 | 0 | 0 |
| Windows x64 | 0/12 | 0 | 0 | 0 | 0 |

## Cold project builds

Four of ten projects completed on the M1 Pro. The remote cold suite completed zero of thirty project pairs. Each cell gives Cargo first and Subrosa second.

| Project | Elapsed (s) | CPU (s) | Peak memory (MiB) | Host writes (MiB) |
| --- | --- | --- | --- | --- |
| semver | 1.257 / 0.736 | 1.01 / 0.85 | 105.7 / 65.7 | 10.4 / 7.5 |
| ripgrep | 6.519 / 5.906 | 30.14 / 31.64 | 764.2 / 601.5 | 269.4 / 279.0 |
| tokio | 7.001 / 4.374 | 20.84 / 15.17 | 629.6 / 520.7 | 241.7 / 130.8 |
| image | 14.519 / 13.606 | 65.74 / 70.01 | 1093.2 / 903.6 | 709.0 / 511.2 |

Semver and Tokio exceeded the 10% threshold. Ripgrep and image finished within 10%. These four projects give no full-corpus ranking.

## Limits

On the M1, the cold ripgrep check took 5.000 s with Cargo and 7.155 s with Subrosa.
The cold release build took 14.742 s with Cargo and 16.734 s with Subrosa.
On Linux x64, editing and testing semver took 352 ms with Cargo and 428 ms with Subrosa.
Windows produced no release timing pair. Both tools passed the `+crt-static` flag check with different compilers.
The v0.1 campaign produced no Bevy CI runner-minute comparison or new measurements against other build tools.

[All release measurements](README.md) · [Raw samples](raw/v0.1/measurements.jsonl) · [Earlier competitor comparisons](hero/README.md) · [Earlier cold-build study](https://github.com/rebasedinc/subrosa/blob/11879e0b3a9fdd23a98dfd6499f42f088ec228d8/benchmarks/raw/2026-12-10/additional/follow-up.md)
