# M4 — Private spot beta

```yaml
id: M4
type: phase
status: not_started
entry_gate: G-M3
exit_gate: G-M4
updated: 2026-10-17
```

**Outcome:** A measured invite-only spot beta and an evidence-based spot MVP acceptance decision.

**Exit gate `G-M4`:** All M4 tasks accepted; technical KPIs hold over the full 14-day beta; adoption/retention results have honest sample sizes and observation windows; owners record spot acceptance or specific remediation.

**Execution rules:** Read [the backlog contract](README.md) before using task states, dependencies or evidence paths. All tasks inherit the phase entry gate. Existing source is a starting point, not completion evidence. Paths for proposed documents/services are outputs to create, not claims they already exist.

## Epic index

| ID | Epic | Owner role | Priority |
| --- | --- | --- | --- |
| M4-E01 | [Cohort onboarding and product measurement](#m4-e01) | Product + frontend | P1 |
| M4-E02 | [Beta operations and MVP acceptance](#m4-e02) | Operations + QA + product | P0 |

<a id="m4-e01"></a>
## M4-E01 — Cohort onboarding and product measurement

```yaml
id: M4-E01
parent: M4
type: epic
status: not_started
owner_role: Product + frontend
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P1
```

**Outcome:** Measure genuine user outcomes without mixing bots and staff into adoption.

**Code/document scope:** apps/frontend; application backend; proposed analytics definitions.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m4-e01-t01"></a>
### M4-E01-T01 — Prepare onboarding and cohort instrumentation

```yaml
id: M4-E01-T01
parent: M4-E01
type: task
status: not_started
depends_on: [M3-E03-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Beta onboarding guide and event/cohort definitions.

**Acceptance:** First sign-in, first fill and repeat trading can be measured; staff/bot flags and timestamps support the exact roadmap denominators.

**Required evidence:** Instrumentation fixture results and privacy-reviewed cohort schema.

**Subtasks (execute in order):**

- [ ] `M4-E01-T01-S01` — Define invited/signed-in/activated cohorts, event IDs/times and staff/bot exclusion without unnecessary personal data.
- [ ] `M4-E01-T01-S02` — Instrument onboarding, first fill, failed attempts and returning trading; deduplicate events across retries.
- [ ] `M4-E01-T01-S03` — Prepare invite/support materials and test-funds explanation; keep sending invitations as an explicitly assigned human/authorized action.

<a id="m4-e01-t02"></a>
### M4-E01-T02 — Operate the invited cohort

```yaml
id: M4-E01-T02
parent: M4-E01
type: task
status: not_started
depends_on: [M4-E01-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Cohort observation log and prioritized feedback register.

**Acceptance:** Onboarding/support works for invited users; issues are reproducible and classified; no human adoption is inferred from simulated accounts.

**Required evidence:** Cohort counts, support cases and reproduction evidence.

**Subtasks (execute in order):**

- [ ] `M4-E01-T02-S01` — Have the authorized owner recruit the target cohort and record invitation/sign-in counts; do not manufacture users to meet targets.
- [ ] `M4-E01-T02-S02` — Observe first-trade friction and collect feedback with event references and minimal necessary personal information.
- [ ] `M4-E01-T02-S03` — Triage findings by money correctness, security, availability and usability; link fixes and regression evidence to their original tasks.

<a id="m4-e02"></a>
## M4-E02 — Beta operations and MVP acceptance

```yaml
id: M4-E02
parent: M4
type: epic
status: not_started
owner_role: Operations + QA + product
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Separate technical release gates from product learning and approve the next phase explicitly.

**Code/document scope:** Staging/beta telemetry; docs/evidence/M4; docs/MVP_PLAN.md.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m4-e02-t01"></a>
### M4-E02-T01 — Measure the full beta operating window

```yaml
id: M4-E02-T01
parent: M4-E02
type: task
status: not_started
depends_on: [M4-E01-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Fourteen-day technical KPI report and incident log.

**Acceptance:** All technical beta thresholds pass for the complete window; missing probes count as unavailable; incidents and exclusions are disclosed.

**Required evidence:** Raw observation boundaries, daily metrics and remediation/revalidation results.

**Subtasks (execute in order):**

- [ ] `M4-E02-T01-S01` — Run one-minute authenticated probes and continuous settlement/accounting monitoring over the agreed 14-day window.
- [ ] `M4-E02-T01-S02` — Operate alerts, liquidity monitoring and support; halt/contain incidents under the runbook and track their exact impact.
- [ ] `M4-E02-T01-S03` — Compute availability/errors and other scorecard results without hiding maintenance or gaps; record whether failures require a new acceptance window.

<a id="m4-e02-t02"></a>
### M4-E02-T02 — Review adoption and accept the spot MVP

```yaml
id: M4-E02-T02
parent: M4-E02
type: task
status: not_started
depends_on: [M4-E02-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Spot MVP acceptance report and next-phase priorities.

**Acceptance:** Activation, time-to-first-trade and retention use specified cohorts; immature retention cohorts remain pending; all spot gates have a recorded result.

**Required evidence:** KPI calculations, evidence links and owner acceptance decision.

**Subtasks (execute in order):**

- [ ] `M4-E02-T02-S01` — Calculate activation and first-trade time with sample sizes; measure retention only for users with the full observation window.
- [ ] `M4-E02-T02-S02` — Wait for required cohort observation periods or report insufficient evidence; do not force mature retention into a fixed calendar deadline.
- [ ] `M4-E02-T02-S03` — Review technical gates and product learnings; record acceptance or remediation and update M5/M6 estimates without automatically starting real-money operations.
