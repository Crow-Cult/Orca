# Cross-document traceability checks for the M0 planning and specification documents.
# Run from the repository root: python3 docs/evidence/M0/logs/14-traceability-check.py
import glob
import re

problems = []


def read(path):
    return open(path, encoding="utf-8").read()


def rows(text):
    for line in text.splitlines():
        if line.startswith("| ") and not line.startswith("| ---"):
            yield [c.strip() for c in line.strip().strip("|").split("|")]


AC_ID = r"AC-M\d-(?:NEW)?\d+"


def table_rows(text):
    """Yield every table body row as a dict keyed by its own table's header."""
    header = None
    for line in text.splitlines():
        if not line.startswith("| "):
            header = None
            continue
        if line.startswith("| ---"):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if header is None:
            header = cells
        else:
            yield dict(zip(header, cells))


def scenario_rows(text):
    return (r for r in table_rows(text) if re.fullmatch(AC_ID, r.get("ID", "")))


def section(text, start, end=r"^## "):
    m = re.search(start, text, flags=re.M)
    rest = text[m.end():]
    e = re.search(end, rest, flags=re.M)
    return rest[: e.start()] if e else rest


plan = read("docs/MVP_PLAN.md")
matrix = read("docs/planning/acceptance-matrix.md")
workflow = read("docs/specs/order-workflow.md")
security = read("docs/specs/security-boundaries.md")
ownership = read("docs/planning/ownership.md")
backlog = "".join(read(p) for p in glob.glob("docs/backlog/M*.md"))

# 1. Every KPI name in the MVP plan scorecard is measured by at least one scenario.
kpis = [r[0] for r in rows(section(plan, r"^## KPI scorecard")) if r[0] != "KPI"]
matrix_rows = list(scenario_rows(matrix))
ac_list = [r["ID"] for r in matrix_rows]
for a in sorted({a for a in ac_list if ac_list.count(a) > 1}):
    problems.append(f"Duplicate scenario ID {a}")
for k in kpis:
    if not any(k in r.get("KPI", "") for r in matrix_rows):
        problems.append(f"KPI not covered by any scenario: {k}")
print(f"1. KPI coverage: {len(kpis)} scorecard KPIs, {len(matrix_rows)} scenarios")

# 2. Every scenario names tasks, and every cited task ID exists as a backlog task heading.
for r in matrix_rows:
    if not re.search(r"M\d-E\d{2}-T\d{2}", r.get("Tasks", "")):
        problems.append(f"Scenario {r['ID']} names no task")
cited = sorted(set(re.findall(r"M\d-E\d{2}-T\d{2}", " ".join(r.get("Tasks", "") for r in matrix_rows))))
for t in cited:
    if not re.search(rf"^### {t} ", backlog, flags=re.M):
        problems.append(f"Matrix cites unknown task {t}")
print(f"2. Matrix task IDs: {len(cited)} distinct IDs checked against backlog headings")

# 3. Every AC ID cited by the workflow and security specs exists in the matrix.
ac_ids = set(ac_list)
refs = set(re.findall(AC_ID, workflow + security))
for a in sorted(refs - ac_ids):
    problems.append(f"Spec cites unknown scenario {a}")
f_rows = [r for r in rows(workflow) if re.match(r"F\d+$", r[0])]
for r in f_rows:
    if not re.search(AC_ID, r[-1]):
        problems.append(f"Failure point {r[0]} has no acceptance scenario")
sec_rows = [r for r in table_rows(security) if "Boundary" in r]
for r in sec_rows:
    if not re.search(AC_ID, r.get("Acceptance scenario", "")):
        problems.append(f"Security boundary row without scenario: {r['Boundary']} / {r.get('Threat or failure')}")
print(f"3. Scenario references: {len(refs)} distinct AC IDs; {len(f_rows)} failure points; {len(sec_rows)} security boundary rows")

# 4. Every transition has owner, durable acknowledgement, dedup key, retry rule and recovery action.
w_rows = [r for r in rows(workflow) if re.match(r"W\d+$", r[0])]
for r in w_rows:
    if len(r) != 7 or any(not c or c == "—" for c in r[2:]):
        problems.append(f"Transition {r[0]} has an empty owner/ack/dedup/retry/recovery cell")
print(f"4. Transitions: {len(w_rows)} rows checked for 5 required columns")

# 5. Every phase has an accountable role and either a person or an explicit blocker.
p_rows = [r for r in rows(section(ownership, r"^## 1\.")) if r[0] != "Phase"]
for r in p_rows:
    if not r[1] or (r[2].strip("`") == "unassigned" and not re.search(r"U-\d+", r[-1])):
        problems.append(f"Phase row without role or blocker: {r[0]}")
print(f"5. Ownership: {len(p_rows)} phase rows checked")

for p in problems:
    print("PROBLEM", p)
print(f"problems: {len(problems)}")
