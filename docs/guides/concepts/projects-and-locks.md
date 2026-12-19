# Projects and locks

A native project has a `subrosa.toml` for each package and a `subrosa.lock` at its root.

## The manifest

A package manifest can start with these settings:

```toml
[package]
name = "hello"
edition = "2024"
```

The root manifest names the members and holds the settings of the whole project: `[profile]`, `[toolchain]`,
`[target]`, `[policy]`, and `[test]`. An unknown key is an error (`SR1002`).

```toml
[workspace]
members = ["crates/editor", "tools/asset-converter"]
default-members = ["editor"]
```

A workspace can divide its members into domains. Each domain has its own lock and dependency policy.
A root patch covers all domains by default. Import limits each Cargo registry patch to the domain of its workspace.
An independent workspace resolves path dependencies in its own lock, even when the path leads into the parent workspace.
See [Replace a dependency](../manifest.md#replace-a-dependency).
A package claims a native library with `links`. Use one owner for each library in a domain.
Separate programs in different domains can use different owners.
If two members claim the same library in a domain, `sr lock` reports `SR4030`.
If a program links both owners across domains, `sr build --plan` reports `SR4030`.
Change the dependencies of that program to use one owner.

[The native manifest](../manifest.md)

## The lock

`subrosa.lock` records the version of each package and the Rust release:

```toml
[options]
duplicates = "deny-public"
min-publish-age = "1 week"

[toolchain.build]
channel = "stable"
release = "1.100.1"
```

- A build locks a new dependency when it needs one and names each change. `sr lock` writes the lock.
- `--locked` makes a command fail when the lock needs a change.
- `sr update` takes newer versions. The [cooldown](../supply-chain/policy.md#set-a-cooldown) limits new registry choices.
- An independent validator checks each resolution.
- `sr why package <name>` shows why the lock holds a package and its version.

## Next

- [Toolchains](toolchains.md)
