# sr fuzz

Run `sr --format json fuzz [CRATE...]` with one mode below in a trusted workspace.
For ordinary replay of the committed inputs, use [sr test](test.md) with `kind:fuzz`.

| Mode | Scope and effects |
| --- | --- |
| `--input FILE` | Run one regular file on one named crate. Use `-p` for ambiguous names. |
| `--runs N` | Run each selected crate with a fresh scratch corpus and default seed 1. Accepts 0 through 2147483647. |
| `--seconds N` | Reuse the scratch corpus for each crate. Accepts 1 through 2147483647 seconds per crate. |
| `--minimize` | Rewrite the selected corpora for equivalent coverage. This can delete files. Check permission and review the diff. |

For campaigns only, `--seed N` accepts 1 through 4294967295. Without it, timed runs use the seed from libFuzzer.
If you omit the mode, expect `SR0006`. Conflicts and invalid limits give `SR0004`.

- Without names, select all fuzz crates in the root packages. Use `-p` or `--package` to select packages.
- Use [shared options](build-inputs.md) for `--features`, `--all-features`, `--no-default-features`, `--locked` and `--fail-fast`.
  Defaults are host `--target`, `--profile fuzz` and `--sanitize address`. The other sanitizer is `leak`.
  Check the nightly toolchain (`SR2007`) and target support (`SR2008`).
- Require exit 0 and check each `test.status`. Inspect nullable `counters.runs`, `new` and `seed` for campaigns.
  `--no-capture` prints retained process output. On `SR5062`, preserve the reported input and its `found` record when present.
