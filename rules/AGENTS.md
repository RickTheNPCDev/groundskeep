<!--
  groundskeep agent rules: a starting AGENTS.md (or CLAUDE.md) for a repo that agents work in.

  How to use it: copy this file to the root of your repo, fill in every <angle bracket>, and delete
  the rules that do not apply. Keep it short. An agent reads all of it at the start of every
  session, so every line costs attention on every task.

  The idea behind it: a rule an agent can break without anything failing will be broken, so
  each rule here names the mechanism that enforces it (a gate, a hook, a test, a script). When a
  rule has no mechanism yet, it says "review" and is a candidate for one.
  Delete this comment when you are done.
-->

# <Project>: notes for agents

<One paragraph: what the product does, who uses it, and the one or two flows that matter most.>

## Map

| Path | What it is |
| --- | --- |
| `<src/...>` | <the main code> |
| `<docs/...>` | <the docs, and which one to read first> |
| `<scripts/...>` | <the scripts you are allowed to run> |

Recipes for the usual changes (the places each kind of change touches, and the tests that guard
them): <docs/dev/adding-a-route.md>, <docs/dev/adding-a-migration.md>. Symptoms that point at the
wrong cause: <docs/dev/traps.md>.

## Build and test

```bash
<./scripts/test.sh>            # the whole suite, the safe way
<./scripts/test.sh billing>    # one area
<./scripts/check-fast.sh>      # the quick gates CI runs, before every push
```

- **Run tests only through <the script>.** <Say why: for example, a bare test run uses the
  database URL in `.env`, which points at a shared database.> Mechanism: the script refuses any
  other database.
- **A green that tested nothing is not a green.** A filter that matched no test, a test that
  skipped (a missing tool, a missing env var), a fixture with an id no row holds. Read the count
  of tests that ran, not the word `ok`. Mechanism: review, and the script prints the count.
- **Do not trust the exit code of a pipe.** `cmd | tail` returns the status of `tail`. Write the
  output to a file, then read `$?`. Mechanism: review.
- **<One build at a time / the slow step / the flaky test.>** <What happens and what to do.>

## Rules

- **Every repo path a doc or a comment names exists.** Mechanism: `groundskeep` `paths` gate.
- **No file grows past <N> lines.** Split along a seam instead. Mechanism: `size` gate.
- **An exception list only shrinks.** Do not add your case to an allowlist to get to green: fix
  the code. If the exception is right, say why in a `Ratchet-Raise: <key>; <why>` commit
  trailer, which a person reviews. Mechanism: `ratchet` gate.
- **No new dependency without a check first**: advisories, publish history, maintainers, a
  name that looks like a known package. Write what you checked in <docs/dev/dependencies.md>.
  Mechanism: <a test that fails a package with no row / review>.
- **Docs say what the code does today.** Link to the code and its tests instead of copying them.
  Shipped work goes in <CHANGELOG.md>, open work in <docs/roadmap.md>. Mechanism: review.
- **Build it cleanly or stop.** If a feature does not fit the current structure, do not bolt it
  on. Stop and propose the refactor that would make it fit. Mechanism: review.
- **Absence is a decision.** A missing input is refused or named, never read as zero, empty or
  free. Mechanism: tests for the missing case.
- **A status change is a claim.** <`UPDATE ... WHERE status IN (...)`, or a lock>, and the
  comment beside it names the race it closes. Mechanism: review.
- **No secrets.** Never open `.env*` files or key files. Never write a credential into the repo,
  a log or an error message. Mechanism: <gitleaks in CI / a hook>.
- **No personal data in outbound requests**: no email or name in a URL, a header or vendor
  metadata. Use an opaque id. Mechanism: review.
- **<House style>:** <for example, no em dash in text users read>. Mechanism: `chars` gate.

## What needs a person

- Pushing, deploying, and anything that touches a shared or production system: only when asked,
  that time. Approval for one push is not approval for the next.
- A migration that can fail on real data, a change to money or access rules, a new external
  service.
- If a check fails and you cannot make it pass honestly, stop and report what failed, with the
  output. Never weaken a test or a gate to get to green.
