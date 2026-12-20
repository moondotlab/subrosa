# sr toolchain update

Preview `sr --format json toolchain update --plan` in a native workspace with a current lock.
This updates stable or beta within the channel. It preserves locked dependency versions.

Require exit 0 and `rust-change.plan=true`. Compare `previous` with `release` and review `channel` and `path`.
The plan can fetch metadata. Use `--offline` for local inputs only.
After approval, omit `--plan`. Require `plan=false`, inspect `subrosa.lock` and repeat the project checks.

In 0.4.0, use `sr toolchain default stable` to set a user fallback.
Preview `sr toolchain update --user --plan` before switching the exact release. A project pin takes precedence.
Neither user command replaces the project lock or the rustup default.

On `SR2001` for an exact release or dated nightly, use a separate `sr toolchain pin` plan.
On `SR2004`, stop and report the proposed downgrade.
