# sr yank

Obtain approval for the registry, exact version and desired state. Yanking excludes new resolutions and preserves existing locks.

1. Run `sr --format json yank NAME@VERSION --registry NAME`. Add `--undo` only to restore selection.
   Omission selects the member’s sole registry or defaults to `crates-io`. Multiple choices require `--registry`.
   Apply [publication credentials and index wait rules](publish.md), including `--token` precedence.
2. Require exit 0 and one `yank` record. Match `name`, `version` and `registry`.
   Expect `yanked=true` for withdrawal or `false` for undo. An existing match needs no write.
3. `indexed` gives microseconds. On null or `SR7012`, check the index before claiming success.
   `SR7014` means the version was absent. Check the coordinates before another request.
