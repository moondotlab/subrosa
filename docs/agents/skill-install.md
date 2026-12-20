# sr skill install

Register the bundled Cargo migration skill in the intended repository root.

Run `sr --format json skill install [--agent codex|claude-code]`. Check existing instructions and skill files first.

| Agent | Skill directory | Fallback instruction file | Invoke |
| --- | --- | --- | --- |
| `codex` (default) | `.agents/skills/subrosa-migrate` | `AGENTS.md` | `$subrosa-migrate` |
| `claude-code` | `.claude/skills/subrosa-migrate` | `CLAUDE.md` | `/subrosa-migrate` |

The installer registers each existing root instruction file. It creates the fallback only if both files are absent.
Require exit 0. Check `skill.path`, `instructions` and `status` against the files. An identical repeat returns `unchanged`.
On `SR0020`, preserve local changes and report the conflict.
Read the installed `SKILL.md`. Installation alone authorizes no import.
