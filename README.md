# groundskeep

![Janus, the two-faced god of gates, beside a pixel-art gate](.github/banner.webp)

Repo gates for codebases that agents write.

Agents do not break the build. They break the things no build checks: a doc names a file that
moved, a file keeps growing because it is the one already open, an allowlist grows because adding
your case to it is the shortest way to green. Each one is small. Over a few hundred agent
sessions they add up to a repo where the docs mislead and the next agent reads 3,000 lines to
change one.

groundskeep is three things:

1. **A gate CLI** (`groundskeep`, one static binary, any language). It checks the state of the
   repo, not the actions of the agent, and every finding says where, what and how to fix it, in a
   form an agent can act on.
2. **An agent rules template** ([`rules/AGENTS.md`](rules/AGENTS.md)): a starting AGENTS.md or
   CLAUDE.md in which every rule names the mechanism that enforces it.
3. **An audit kit** ([`audit/`](audit/README.md)): the brief, the prompts and the schema for a
   whole-repo audit run by a team of agents, where every finding carries its evidence and a
   second agent tries to refute it.

## The gates

| Gate | Fails when |
| --- | --- |
| `paths` | a file names a repo path that does not exist. Not only Markdown links: any word that starts with a top-level folder (`app/config.rs`), in docs, comments, CI files, scripts. |
| `size` | a file grows past a line limit (blank lines and a trailing test block do not count, if you say so). |
| `chars` | a banned string appears in a set of files (an em dash in UI copy, a leftover `TODO(agent)`). |
| `ratchet` | an allowlist gains a line or a count goes up compared with a base commit, unless a commit says why in a `Ratchet-Raise:` trailer. |

What a finding looks like:

```
docs/setup.md:14: paths: `scripts/dev.sh` does not exist
  fix: point it at the path the file has now, or remove the mention
app/billing.rs: size: 1342 non-blank lines, over the limit of 1000
  fix: split the file along a seam so each part holds one concern
.groundskeep/size.txt:3: ratchet: `app/billing.rs` went from 1290 to 1342 since origin/main
  fix: fix the code instead; if the exception is right, add the commit trailer `Ratchet-Raise: app/billing.rs; <why>`
groundskeep: 3 findings. Gates: paths (1), size (1), chars (skipped: not configured), ratchet (1).
```

`groundskeep explain <gate>` prints what a gate checks and how to fix a finding, so an agent
that meets one can read the rule instead of guessing it.

## Start

```bash
cargo install --locked groundskeep    # or: cargo install --locked --git https://github.com/RickTheNPCDev/groundskeep
cd your-repo
groundskeep init        # writes groundskeep.toml for the languages the repo has
groundskeep check       # see what fails today
groundskeep baseline    # write today's exceptions to .groundskeep/<gate>.txt
git add groundskeep.toml .groundskeep && git commit -m "Adopt groundskeep"
```

From then on, new problems fail and old ones can only go away. An allowlist line is
`<count> <key>`, and the count must match what the gate measures: if you fix part of it, the
gate asks you to lower the number; if you fix all of it, the gate asks you to delete the line.

## In CI

The `ratchet` gate needs a base to compare with, so fetch the history:

```yaml
- uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
  with:
    fetch-depth: 0
- run: cargo install --locked groundskeep
- run: groundskeep check --base origin/${{ github.base_ref || 'main' }}
```

Or the action in this repo: `uses: RickTheNPCDev/groundskeep@v0.1.0` with `base: origin/main`.

Locally, `groundskeep check` runs every gate except `ratchet` (no base). In a pre-commit hook,
`groundskeep check --only paths,size,chars` is fast: it reads text files once and asks git twice.

## Exit codes and output

`0` no findings, `1` findings, `2` a usage or config error (an unknown key in the config is an
error, not a default). `--format json` prints the findings as JSON, for a bot or an agent.

## Configuration

`groundskeep.toml` at the repo root (or `--config <file>`). A gate runs when its section is
present. [`groundskeep.toml`](groundskeep.toml) in this repo is a real one; `groundskeep init`
writes a commented starter.

```toml
exclude = ["**/node_modules/**", "**/*.lock"]   # no gate reads these

[paths]
files = ["**/*.md", "**/*.rs", "**/*.yml"]   # files whose text is read
skip = ["CHANGELOG.md"]                       # history on purpose
roots = []                                    # empty: every top-level folder
links = true                                  # relative Markdown links too

[size]
max_lines = 1000
files = ["**/*.rs", "**/*.ts"]
stop_at = ["#[cfg(test)]"]                    # stop counting at the test block
count_blank = false

[[chars]]
id = "em-dash"
find = ["\u2014"]
files = ["web/src/**/*.tsx"]
fix = "use a colon, a comma or a full stop"

[ratchet]
base = "origin/main"                          # or --base
lists = ["lint-baseline.txt"]                 # other shrink-only lists, one entry per line
```

## What the `paths` gate counts as a path

A word with a `/` that starts with a top-level folder of the repo (or one of `roots`). In
Markdown, also a word that starts with `./` or `../`, and the target of a relative link. It
exists when it is a file or a folder in the working tree, from the repo root or from the folder
of the file that names it. A path that `.gitignore` ignores (`dist/`, `.env`) passes: it is local
by design. A word with a placeholder in it or next to it (`<name>`, `{id}`, `*`, `...`) is an
example, and a brace list (`app/{a,b}.rs`) names each member. URLs, absolute paths and links
that start with `/` (site routes) are skipped. In code, a relative word is usually an import that the
compiler resolves (`./<name>`), so only root-prefixed words are read there.

With `roots = []`, the roots are the top-level folders that exist now. If a whole top-level
folder goes away, mentions of it stop counting as paths: list your roots in `roots` to keep
them checked.

## Where it came from

The gates, the rules and the audit method come from a production codebase of about 750k lines
that agents work in every day. Each gate exists because its failure happened there more
than once.

Related tools: [`ratchets`](https://crates.io/crates/ratchets) and
[`code-baseline`](https://crates.io/crates/code-baseline) keep lint counts that only go down;
[rumdl](https://crates.io/crates/rumdl)'s MD057 checks Markdown link targets;
[`cargo-vet`](https://github.com/mozilla/cargo-vet) records dependency audits for Cargo.
groundskeep differs in that it checks path mentions in any text file, works across languages,
and writes its findings for an agent to act on.

## License

MIT or Apache-2.0, at your choice.
