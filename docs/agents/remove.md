# sr remove

Use `sr --format json remove NAME... -p PACKAGE` to remove native dependencies and their feature references.

The default is the current member's unconditional `[deps]`. Use `--package` or `-p` for another member.
Match the original `--test` or `--build` and `--when 'cfg(…)'` if applicable.
Confirm the consumer, alias and references before removal.

Check `edit.file` and `key` with null `value` for each removed entry. Review feature edits and apply the [lock checks](lock.md).
On `SR1006`, check the name and table. Avoid broadening the edit. Test affected feature combinations.

Use `sr remove --tool NAME` for a project tool. This leaves personal installations intact.
Check removal of `tools.NAME` and `[tool.NAME]` from the root manifest and lock. Preserve unrelated versions.
