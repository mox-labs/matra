# Matra

@AGENTS.md

`AGENTS.md`, imported above, holds the rules every agent works under. This file holds only what is specific to Claude Code.

## Session notes

A local, untracked `.claude/logs/SESSION-RESUME.md` may hold session notes. It is a convenience, not a record: anything a later session must rely on belongs in a proposal, a plan's status log, a tracking issue, or the CHANGELOG.

## The contributor plugin

`.claude/plugins/matra-dev/` is a plugin holding the agents, the skills, the formatter hook and a mod (`hooks/open-work.tsx`) that lists matra's open issues and pull requests at session start; `claude plugin test .claude/plugins/matra-dev` runs its tests. `.claude/settings.json` registers this checkout as the marketplace `matra-local` and enables it, so it loads once the folder is trusted, with nothing to install. Its parts carry its name: `matra-dev:reviewer`, `matra-dev:aces`. `/matra-dev:review` (`.claude/plugins/matra-dev/skills/review/SKILL.md`) convenes the agents for a pull request by the paths its diff touches.

A session in a git worktree loads the plugin from the main checkout, not from the worktree. To run a worktree's own copy, start it with `claude --plugin-dir .claude/plugins/matra-dev`.
