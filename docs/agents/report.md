# sr report

Run `sr --format json report [CODE]` to prepare a local report. Omit the code if unknown.
On `SR0007`, check the code with [sr explain](explain.md).

Require exit 0 and one `report` record with `schema=1`.
Review `version`, `revision`, `target`, `os`, `os_version`, `cpus`, `memory_mib`, `memory_limit_mib`, `glibc` and `write_rule`.
Check `code` and `panic` when present. Keep null values distinct from zero.

Human output includes a GitHub issue link on stderr. Opening it sends the report to GitHub.
Get approval before opening the link or submitting an issue.
