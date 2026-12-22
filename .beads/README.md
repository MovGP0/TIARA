# Beads - AI-Native Issue Tracking

Welcome to Beads! This repository uses **Beads** for issue tracking - a modern, AI-native tool designed to live directly in your codebase alongside your code.

## What is Beads?

Beads is issue tracking that lives in your repo, making it perfect for AI coding agents and developers who want their issues close to their code. No web UI required - everything works through the CLI and integrates seamlessly with git.

**Learn more:** [github.com/steveyegge/beads](https://github.com/steveyegge/beads)

## Quick Start

### Essential Commands

```bash
# Create new issues
bd create "Add user authentication"

# View all issues
bd list

# View issue details
bd show <issue-id>

# Update issue status
bd update <issue-id> --claim
bd update <issue-id> --status done

# Sync with Dolt remote
bd dolt push
```

### Working with Issues

Issues in Beads are:
- **Git-native**: Stored in Dolt database with version control and branching
- **AI-friendly**: CLI-first design works perfectly with AI coding agents
- **Branch-aware**: Issues can follow your branch workflow
- **Sync-ready**: Uses Dolt remotes for backup and team sharing

## Repository recovery snapshot

`.beads/issues.jsonl` captures issues, comments, labels, and dependency links
for recovery after a local database loss. Continue using `bd` and Dolt for
normal work. Before preparing a Git change that includes issue updates, run
`bd export -o .beads/issues.jsonl` to refresh the snapshot immediately.

In a fresh clone or after a database loss, run `bd bootstrap --dry-run` to
check which recovery source it will use. If the plan selects the repository
snapshot, run `bd bootstrap --yes`. To initialize an empty workspace directly
from the export, run `bd init --from-jsonl --prefix TIARA --non-interactive
--skip-agents --skip-hooks`. For an isolated restore in a scratch clone, clear
`BEADS_DOLT_SHARED_SERVER` in the current shell to use embedded Dolt. If a
replacement database already exists, confirm that `bd stats` reports zero issues
before running `bd import .beads/issues.jsonl` as a recovery step. Verify the
restored issues with `bd stats` and
`bd dep cycles`. Keep JSONL recovery separate from normal Dolt sync. The
snapshot contains issue records and links. Dolt history and branches require
a Dolt backup or a Dolt remote.

## Why Beads?

✨ **AI-Native Design**
- Built specifically for AI-assisted development workflows
- CLI-first interface works seamlessly with AI coding agents
- No context switching to web UIs

🚀 **Developer Focused**
- Issues live in your repo, right next to your code
- Works offline, syncs when you push
- Fast, lightweight, and stays out of your way

🔧 **Git Integration**
- Dolt-native sync via bd dolt push / bd dolt pull
- Branch-aware issue tracking
- Dolt-native three-way merge resolution

## Get Started with Beads

Try Beads in your own projects:

```bash
# Install Beads
curl -sSL https://raw.githubusercontent.com/steveyegge/beads/main/scripts/install.sh | bash

# Initialize in your repo
bd init

# Create your first issue
bd create "Try out Beads"
```

## Learn More

- **Documentation**: [github.com/steveyegge/beads/docs](https://github.com/steveyegge/beads/tree/main/docs)
- **Quick Start Guide**: Run `bd quickstart`
- **Examples**: [github.com/steveyegge/beads/examples](https://github.com/steveyegge/beads/tree/main/examples)

---

*Beads: Issue tracking that moves at the speed of thought* ⚡
