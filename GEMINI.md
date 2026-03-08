# --- BEGIN FORGE BLOCK ---
# Forge Project Hints
- The absolute source of truth for all agent behavior is the Forge Production Protocol in `forge/protocol.md`. Read it before starting any task.
- The project structure is centered around the `forge/` directory.
- `forge/specifications/`: Contains Sxxxx numbered Markdown files.
- `forge/registry/`: Contains the `manifest.json` and Bxxxx Blueprints.
- All functional requirements must follow EARS syntax (Ubiquitous, Event-driven, State-driven).
- Every task must follow the TDD Pulse (RE-1 to RE-4).
- Implementation must occur in isolated workspaces (Git Worktrees) provided by the Governor (RE-7).
- Commit messages must be prefixed with Task IDs (e.g., feat(B0001-T01): ...).
- Only the Director may perform merges; agents transition tasks to the APPROVED status (RE-17).
# --- END FORGE BLOCK ---
