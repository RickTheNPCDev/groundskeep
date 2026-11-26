# Audit fix plan (<date>)

The source of truth for each item is REPORT.md (evidence, fix sketch, tests). The decisions are
in DECISIONS.md. This file says HOW the waves run.

## Branches and releases

- One branch per wave, one commit per item. The commit message names the id
  (`fix(billing): A4-002 ...`), so the control audit can find it.
- A wave merges when it is green. <Who pushes, who deploys.>
- A change that can fail on production data (a constraint validated, a column dropped) waits
  for a read-only count on production, and ships one release later.

## How each item is done

1. Read the item in REPORT.md, then read the code again: the repo moved since the audit.
2. Write the test first, and see it FAIL for the right reason. A test that passes before the
   fix proves nothing.
3. Make the smallest clean fix. If a clean fix needs a refactor, stop and write it up.
4. Run the tests for that area, then the gates.
5. A second agent reviews the diff against the item: does it fix the failure as written, and
   does it break anything else?

## Running it with agents

- One implementer at a time on a part that builds slowly or shares a machine. Parts that do not
  share a build (docs, CI config, frontend) can run in parallel, each in its own worktree.
- After each wave: the full suite once, the linters, then the deploy to a test environment, and
  one check that it works there.

## Order

<For example: (a) security and money, (d) CI savings early (every later wave then costs less),
(b) state machines, (c) deletions, (e) performance, (f) dependencies, (h) docs and agent files,
(g) refactors (large items need a written plan first), (i) gates last, so each kind of finding
the audit made becomes a check that keeps it from coming back.>
