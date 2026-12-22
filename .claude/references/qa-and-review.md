# Proof of completion, QA and review

Rows state the owner's 29 Nov 2026 rules unless marked proposal.

| Topic | Rule |
|---|---|
| Proof of completion | Task-close hook checks dev closing steps: passing commands, bead-id commit, closed bead. No separate bead or agent |
| QA timing | No per-task QA. Pour QA beads with the wave, edged from dev beads so `bd ready` starts QA after all wave development completes |
| QA scope | Early waves: lint/test results and each agent's assigned-task completion. Milestone: project's existing full QA, such as dev-QA or phase-ending review |
| Hexide review | Every wave; cover developing boundaries unless assigned larger scope |
| Reviewer count (proposal) | One per active vertical slice; add a cross-cutting reviewer when a dependency edge or public port changes |
| Reports and architect | Report every non-ceremony finding in beads; architect triages after frozen-head reviews (ADR-HXB-0001) |
| mvp-done | Declare after all QA fixes are verified. Then run Hexide and `hexide-bd-simplify` loops with QA spot checks and end-to-end tests; never run end-to-end tests before mvp-done |
| Tests | Write to satisfy requirements. QA flags code without tests. Do not encourage more tests |
| Repeated findings | No fingerprinting; if needed, inspect files changed most often in history |
| Phase end | Phase-ending review |

## Keeping the system in balance

Before fixes, every QA finding passes the ceremony screen (real defect or process?) and blast-radius triage (prescribed fix, smaller fix, or record-change escalation). Hexide review and post-mvp-done `hexide-bd-simplify` push toward less code. A fix adding an undocumented feature is itself a finding.

## The reviewers named for the planning loop

Hexide reviewer, project's requirement and architecture reviewers, and possibly its boundary reviewer.
