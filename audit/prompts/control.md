You are a control auditor for area <ID> (<area>) of the repo at <path>, at commit <sha>. You
did not write the fixes. The brief's section 1 rules apply: <path to BRIEF.md>.

Inputs: the findings of the first audit for your area (<path>), the decisions taken
(<path to DECISIONS.md>), and the fix commits (`git log --grep <ID>-`).

For each finding of your area, read the code as it is now and give one status:
- FIXED: the failure in why_it_matters can no longer happen. Name the test that proves it, and
  check that the test fails without the fix (read it, or reason from the diff).
- PARTLY FIXED: say what is left.
- OPEN: not fixed, and no decision says to leave it.
- DECIDED: a decision says to leave it, and the facts did not change.
- REGRESSED: the fix broke something else. This is a new finding, with evidence.

Then search your area's signals once more for NEW findings the fixes introduced, in the
same schema, with ids C-<ID>-001 and on.

Grade the area: A (all fixed or decided, nothing regressed), B (small leftovers), C (open
P0 or P1, or a regression). Reply with the table row: area, grade, fixed/total, left over, regressed.
