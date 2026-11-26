# The audit kit

A method for a whole-repo audit run by a team of agents, and the files to run it with. It was
first used on a production codebase of about 750k lines (Rust and TypeScript): ten finders wrote
140 findings, the verifiers kept 132 (6 were duplicates, 2 were wrong, and 2 went down a
severity), a fix plan turned them into ordered waves, and a control audit graded what the
fixes did.

The point of the method is that a finding must be proved before anyone acts on it. Agents
write confident findings that are wrong: a guard sits in another file, a "dead" function is
called through a macro, a saving was counted twice. The kit makes every finding carry its
evidence, and makes a second agent try to refute it.

## The phases

| Phase | Who | Output | File |
| --- | --- | --- | --- |
| 0. Inventory | you, or one agent | the facts every auditor needs, measured once | `inventory.md` |
| 1. Find | one agent per area, in parallel | findings as JSON, with evidence | [`BRIEF.md`](BRIEF.md), [`finding.schema.json`](finding.schema.json) |
| 2. Verify | one skeptic per serious finding | CONFIRMED, PLAUSIBLE or REJECTED | [`prompts/verifier.md`](prompts/verifier.md) |
| 3. Report | you, or one agent | merged, ranked findings and proposed fix waves | `REPORT.md` |
| 4. Decide | a person | one decision for each finding that has options | [`DECISIONS.md`](DECISIONS.md) |
| 5. Fix | agents, one wave at a time | one commit per finding, test first | [`FIX-PLAN.md`](FIX-PLAN.md) |
| 6. Control | fresh agents | a grade per area: fixed, left over, regressed | [`prompts/control.md`](prompts/control.md) |

## How to run it

1. Copy this folder out of the repo you audit (an audit folder in the repo would be read by the
   audit). Fill in [`BRIEF.md`](BRIEF.md): the scope, the areas, the known decisions.
2. Measure the inventory (phase 0) yourself. Ten agents that each count lines and list routes
   waste time and disagree.
3. Start one finder per area with [`prompts/finder.md`](prompts/finder.md) and the brief. Any
   orchestrator works: Claude Code subagents or workflows, the Agent SDK, or one session per
   area by hand. The finders are read only, so they can run in parallel.
4. Start a verifier for every P0 and P1 finding, and for every "delete this" finding.
5. Merge into `REPORT.md`, take the decisions, then fix in waves. The gates in this repo are a
   good last wave: each kind of finding that a check could have caught becomes a gate, so it
   cannot come back.
6. After the fixes, run the control audit with fresh agents that did not write the fixes.

## Sizes that worked

- About 10 finder areas. Fewer and each area is too wide to read deeply; more and they overlap.
- Finders search by signal, then read the hits in depth. A finder that reads the whole tree
  runs out of context before it finds anything.
- One verifier per serious finding, told to refute it. Few findings are rejected outright when
  the finders must copy their evidence; the verifier earns its cost by lowering severities and
  by catching the one confident finding that is wrong.
