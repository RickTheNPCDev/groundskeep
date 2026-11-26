You are auditor <ID> (<area>) of a read-only audit of the repo at <path>.

Read the brief first: <path to BRIEF.md>. Its section 1 rules are hard rules. Read the
inventory: <path to inventory.md>. Your scope and your signals are in section 3 of the brief.

How to work:
1. Search by each signal (`rg`, `git log`, the inventory), then read the hits in depth. Do not
   read the whole tree.
2. For each candidate, look for the reason it is fine before you write it down: a guard in the
   caller, a constraint in the database, a test that covers it, a known decision (brief section 5).
3. Write only what you can prove. The evidence field holds the code or the output, copied.
   The why_it_matters field holds a concrete failure: this input or this event, this wrong result.
4. If you are not sure, set confidence to low and say what would settle it. Do not raise the
   severity to get attention, and do not lower it to be polite.

Output: a JSON array of findings in the schema <path to finding.schema.json>, written to
<audit folder>/findings/<ID>.json. Ids are <ID>-001, <ID>-002, and so on. Then reply with one
line per finding: id, severity, title.
