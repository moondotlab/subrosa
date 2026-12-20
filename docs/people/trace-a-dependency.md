# Trace a dependency

Find the requirement that selected a package before changing its version.

1. Name a registry or Git package in the lock. For example, run `sr why package cfg-if`.
2. Follow the path from your workspace to the package. Read the manifest key and the reason for the selected version.

   ```text
   path: welcome → cfg-if 1.0.4
   required: `cli/subrosa.toml` requires `cfg-if ^1` at `deps.cfg-if`
   ```

If you get `SR6012`, check the spelling and the lock. Workspace membership alone does not create a version record.

## Why two versions?

Compare both paths. Check whether the callers can use one compatible version from the same source.

Under `[policy]`, the default `duplicates = "deny-public"` rejects duplicates behind a dependency marked `public = true`.
It warns about other duplicates with `SR6004`. Use `duplicates = "deny"` to reject those too.

## Which feature enabled it?

Use the same package and feature options as the build. For example, the `welcome` package enables `greet/formal` through `polite`.

```sh
sr why feature greet/formal -p welcome -F polite
```

The result shows each step that enabled `formal`. On `SR4003`, check the selected package, target and features.

[Change a dependency](change-a-dependency.md) · [Require an audit](require-an-audit.md)
