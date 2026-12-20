# sr skill install

Register the bundled Cargo migration skill in the intended repository root.

Run `sr --format json skill install [--agent codex|claude-code]`. Check existing instructions and skill files first.

| Agent | Skill directory | Fallback instruction file | Invoke |
| --- | --- | --- | --- |
| `codex` (default) | `.agents/skills/subrosa-migrate` | `AGENTS.md` | `$subrosa-migrate` |
| `claude-code` | `.claude/skills/subrosa-migrate` | `CLAUDE.md` | `/subrosa-migrate` |

The installer registers each existing root instruction file. It creates the fallback only if both files are absent.

Require exit 0. Compare `skill.path`, `instructions` and `status` with the files. An identical request returns `unchanged`.
On `SR0020`, preserve local changes and report the conflict.
Read the installed `SKILL.md`. Installation does not authorize import.
