# Checks relative links and #anchors (GitHub-style heading slugs) in M0 documents.
# Run from the repository root: python3 docs/evidence/M0/logs/12-doc-link-check.py
import os
import re

FILES = [
    "docs/README.md",
    "docs/MVP_PLAN.md",
    "docs/backlog/M0_SCOPE_AND_BASELINE.md",
    "docs/services/runtime-map.md",
    "docs/specs/spot-mvp.md",
    "docs/specs/markets-money-identity.md",
    "docs/specs/order-workflow.md",
    "docs/specs/security-boundaries.md",
    "docs/specs/fee-schedule.md",
    "docs/specs/solana-funding.md",
    "docs/decisions/README.md",
    "docs/planning/ownership.md",
    "docs/planning/acceptance-matrix.md",
    "docs/evidence/M0/baseline.md",
    "docs/evidence/M0/acceptance.md",
    "apps/scorpius/README.md",
    "apps/scorpius/TESTING.md",
    "apps/scorpius/tests/README.md",
    "apps/scorpius/docs/MANUAL_TESTING.md",
] + sorted(
    os.path.join("docs/evidence/M0", f)
    for f in os.listdir("docs/evidence/M0")
    if f.startswith("M0-") and f.endswith(".md")
)


def slugs(path):
    out, seen, in_code = set(), {}, False
    text = open(path, encoding="utf-8").read()
    for line in text.splitlines():
        if line.startswith("```"):
            in_code = not in_code
            continue
        if in_code:
            continue
        m = re.match(r"^#{1,6}\s+(.*)", line)
        if m:
            s = re.sub(r"[^\w\- ]", "", m.group(1).strip().lower()).replace(" ", "-")
            n = seen.get(s, 0)
            seen[s] = n + 1
            out.add(s if n == 0 else f"{s}-{n}")
    out |= set(re.findall(r'<a id="([^"]+)"', text))
    return out


bad = total = 0
for f in FILES:
    if not os.path.exists(f):
        print("MISSING FILE", f)
        bad += 1
        continue
    text = re.sub(r"```.*?```", "", open(f, encoding="utf-8").read(), flags=re.S)
    for target in re.findall(r"\]\(([^)\s]+)\)", text):
        if re.match(r"^(https?:|mailto:)", target):
            continue
        total += 1
        path, _, anchor = target.partition("#")
        dest = os.path.normpath(os.path.join(os.path.dirname(f), path)) if path else f
        if not os.path.exists(dest):
            print(f"BROKEN {f}: {target}")
            bad += 1
        elif anchor and dest.endswith(".md") and anchor not in slugs(dest):
            print(f"BAD ANCHOR {f}: {target}")
            bad += 1
print(f"checked {total} relative links in {len(FILES)} files; problems: {bad}")
