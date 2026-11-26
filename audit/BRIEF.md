# Audit brief: <repo> (<date>)

Goal: <a safe, scalable and clean codebase>. This audit FINDS and PROVES. It changes nothing.
The report feeds a second plan (the fix waves).

## 0. What we audit

<Measured, not guessed: languages and line counts per area, the biggest files, the CI jobs and
their run times, the number of migrations, the docs. Phase 0 writes the rest to inventory.md.>

## 1. Rules for every audit agent

1. READ ONLY. No edits, no commits, no branch changes. <No build or test run, if two at once
   would overload the machine.> No package install.
2. Allowed: `rg`, `git log`, `git blame`, `git show`, `ls`, `wc`, <read-only metadata commands>,
   web lookups for facts about dependencies.
3. Never open `.env*` files, credentials or key files. If a secret appears in tracked code,
   report the file, the line and the kind of secret, NEVER the value.
4. No calls to production or staging systems. No personal data in any outbound request.
5. Every finding needs evidence: `file:line` plus the code or the command output that proves
   it. "Looks unused" is not a finding. "No caller under `rg` for X in <the folders>, including
   macros, serialization and route tables" is.
6. Known decisions (section 5) are NOT findings. Report one only if its facts changed.
7. Output: one JSON file per agent in <the audit folder>/findings/, in the schema of
   `finding.schema.json`.

## 2. Phase 0: shared inventory

One file, `inventory.md`, so that no agent spends time to measure the same things:
<lines per area, the 50 biggest files, the module or package graph, the HTTP routes, the
database tables and their status-like columns, the CI jobs with durations, each doc with its last
commit date and the paths it names, and the lessons your team already learned the hard way, as a
checklist.>

## 3. Phase 1: the areas

Each agent has ONE area and a list of signals. It searches by signal, then reads the hits in
depth. It does not read the whole tree.

| # | Area | Scope |
| --- | --- | --- |
| A1 | State machines, backend | <paths> |
| A2 | State and performance, frontend | <paths> |
| A3 | Performance, backend | <paths> |
| A4 | Security, backend | <paths> |
| A5 | Security, edge (frontend, CI, hosts, scripts) | <paths> |
| A6 | Dead code and simplification, <language 1> | <paths> |
| A7 | Dead code and simplification, <language 2> and scripts | <paths> |
| A8 | Architecture and how well agents can work in the repo | whole repo, structure not lines |
| A9 | Docs and dependencies | <paths> |
| A10 | CI time and cost | <the CI config>, run data |

### Signals per area

**State machines.** A status or kind stored as text, or two or more booleans on one row. For
each one: every writer; whether each write guards the state it leaves (`WHERE status = ...`)
and checks the rows it changed; terminal states that can be left; states with no exit (a job
stuck after a crash or a deploy); retries and refunds that can run twice; a constraint in the
database that differs from the enum in the code. Output per machine: the states, the edges in
the code, the edges that are missing or unguarded.

**Frontend state and performance.** Two or more booleans for one process, effects that set
state from state, stores whose fields can contradict each other, polling with no stop state,
optimistic updates with no rollback, big static imports, request waterfalls, long lists with
no virtualization, big assets.

**Backend performance.** A query in a loop, unbounded queries (no limit, no pagination), a
query with no index behind it, blocking calls in async code, whole files read into memory where
a stream fits, per-request work that can be cached, pool sizes and timeouts.

**Security, backend.** For every route: who may call it, and does every query it runs scope to
the caller's tenant? Ids from the client (IDOR), SQL built with string formatting, URLs the
server fetches (SSRF), upload limits, path traversal, signed URL scope and expiry, webhook
signatures, money races (spend twice, refund twice), rate limits on login and costly routes,
secrets or personal data in logs, error bodies that leak internals.

**Security, edge.** Raw HTML rendering, token storage, CSP and headers, open redirects,
`postMessage`. CI: actions pinned by sha, token permissions, secrets exposed to pull requests.
Hosts and images: root user, open ports, pinned base images. Scripts: secrets in arguments.

**Dead code and simplification.** Public items with no caller, modules in no module tree, flags
that are always on or off, routes the client never calls, columns never read or never written,
helpers no test uses. Duplicated logic, wrappers that add nothing, long match arms that are data,
files with three or more concerns (with a split proposal). Each item says "no regression
because ..." and names the tests that cover it.

**Architecture and agent workability.** Cycles, a module every other one imports, layering
breaks, domain logic in handlers. For agents: is there an AGENTS.md with the real commands,
the traps and a map? Is each usual change (a route, a migration, a provider) a recipe or
archaeology? Which files must an agent read whole? Which rules could be a mechanical gate
(see the gates in this repo) instead of a sentence?

**Docs and dependencies.** Each doc against the code it names: paths that are gone, behavior that
changed, two docs on one subject. Dependencies: duplicates, a package used for one small
function, one maintainer or no release in two years, two packages that do the same job. Each
item says what replaces it and which feature must stay.

**CI time and cost.** Minutes per job and per runner OS from the run data. The same commit
tested more than once, jobs that run when their paths did not change, cache misses, build time
against run time. Each option: minutes saved per month, risk to quality, money. No option may
drop a check without a replacement that catches the same faults.

## 4. Severity

P0: data loss, money loss, cross-tenant access, a live exploit. P1: a real bug or a big cost
that users or the bill feel. P2: clear debt that slows the team or will cause a bug. P3: polish.

## 5. Known decisions (not findings)

- <A risk the team accepted, with the date and the reason.>
- <A feature that was parked on purpose.>
- <Who may push and deploy.>

## 6. Phase 2 and 3: verify, then report

- A verifier for every P0 and P1 and for every deletion tries to REFUTE it (a guard in another
  place, a caller path that cannot happen, a dynamic use). Verdict: CONFIRMED, PLAUSIBLE or
  REJECTED. Only CONFIRMED and PLAUSIBLE go in the report.
- Savings claims (CI minutes, dependency counts) are derived again from the raw data.
- The report: counts per area and severity, the top 10, one section per area, then the proposed
  fix waves in order, for example: (a) P0 security and money, (b) state machines made explicit,
  (c) safe deletions, (d) CI savings, (e) performance, (f) dependencies, (g) refactors,
  (h) docs and agent files, (i) new gates, so the same kind of finding cannot come back.
