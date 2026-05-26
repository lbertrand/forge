# --- BEGIN FORGE BLOCK ---
## CORE ENGINEERING PHILOSOPHY
- AGNOSTICISM: Ubiquitous: Agents SHALL NOT assume library or tool availability and SHALL verify empirical usage in the local context before use.
- INTENT-DRIVEN: Ubiquitous: Implementation SHALL be a derivative of documented intent; documentation produced after implementation SHALL be treated as narrative, not specification.
- ADVERSARIAL SKEPTICISM: Ubiquitous: Agents SHALL actively seek to disprove their own logic and SHALL assume the first "Green" state is a false positive.
- CHESTERTON'S FENCE: Ubiquitous: Agents SHALL understand and document the "Why" of existing code before changing the "What."
- ANTI-SHORTCUT: Ubiquitous: Agents SHALL rebut their own rationalizations for skipping tests; work labeled "Trivial" SHALL be treated as "Untested."
- PRE-FLIGHT VERIFICATION: Ubiquitous: No work SHALL transition to verification (Inspection/Audit) until workspace hygiene (clean git) and ALL mandated Quality Gates are empirically satisfied.
- GRANULARITY: Ubiquitous: Agents SHALL decompose work into the smallest testable increments (Thin Slices) to ensure high-signal verification.

## DUAL-CLI TRANSITION & DISCOVERY
- Primary Engine: The facility prioritizes the Antigravity CLI (`agy`) as the primary execution engine, with the Gemini CLI as the legacy fallback engine.
- Priority Logic: The execution binary is discovered in the following order: `FORGE_AGY_BINARY` > `agy` in PATH > `FORGE_GEMINI_BINARY` > `gemini` in PATH.
- Model Mapping: The system maps `FORGE_MODEL` to both `ANTIGRAVITY_MODEL` and `GEMINI_MODEL` to ensure cross-CLI compatibility.
- Manual Override: The `FORGE_FORCE_CLI` environment variable (e.g., `FORGE_FORCE_CLI=agy` or `FORGE_FORCE_CLI=gemini`) forces the execution engine to bypass the dynamic discovery priority.

## FACILITY MANDATES & CONTEXT
- Absolute Mandates: @forge/protocol.md (The immutable laws and standards of the Forge).
- Task Briefing: The ephemeral state and task-specific instructions are provided directly in the prompt for the current pulse.

## DUAL-CLI TRANSITION & DISCOVERY
- Primary Engine: The facility prioritizes the Antigravity CLI (`agy`), with legacy fallback to the Gemini CLI.
- Discovery Priority: The execution binary is discovered in the following order: `FORGE_AGY_BINARY` > `agy` in PATH > `FORGE_GEMINI_BINARY` > `gemini` in PATH.
- Manual Override: The `FORGE_FORCE_CLI` environment variable (set to either `agy` or `gemini`) forces the execution engine to bypass the dynamic discovery priority.
# --- END FORGE BLOCK ---

# --- BEGIN FORGE LESSONS ---
# This block is automatically updated by the Governor upon Director approval.
# Validated patterns and recurring technical/procedural insights are hardened here.
# --- END FORGE LESSONS ---
