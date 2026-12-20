# Manage Rust toolchains

Find the compiler a project uses, change its Rust version or free space.

## Which compiler runs?

From the project directory, run these commands.

```sh
sr toolchain list --offline
sr toolchain run rustc -- --version
```

Look for `selected` in the list. A borrowed installation belongs to rustup or another local owner.
Subrosa can download a missing compiler into its own store. Your shell keeps its default.

## Install Rust

Run `sr toolchain install` for the project or `sr toolchain install stable` for the stable channel.
Add `--target wasm32-unknown-unknown` to include that target's standard library.

Use `sr toolchain default stable` to set a personal fallback. An explicit channel works outside a checkout.
Run `sr toolchain update --user --plan` to preview an update. Omit `--plan` to apply it.
An explicit compiler selection takes precedence over the project. The project takes precedence over the fallback.
Subrosa keeps the fallback at the selected release until you update it.

## Change a project's compiler

Start in a Subrosa project with a current `subrosa.lock`. A preview can fetch release metadata.

1. Preview the change. For stable or beta, run `sr toolchain update --plan`.
   For an exact version, run `sr toolchain pin 1.100.1 --plan`.
2. Review the release. Run the same command without `--plan` to apply it.
3. Review `subrosa.toml` and `subrosa.lock` together. Run your project tests.

The compiler update keeps locked package versions.

## Free space

1. Run `sr toolchain remove --unused --plan`. Review the paths and reclaimable bytes.
2. To keep a managed installation offline, run `sr toolchain keep ID` with its ID from the list.
3. Check the plan again. Run `sr toolchain remove --unused` when the list matches your intent.

Use `sr toolchain keep ID --release` to let Subrosa collect that installation again.
