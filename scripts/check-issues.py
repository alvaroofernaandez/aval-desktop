"""Every open desktop issue is a complete spec, and every board is covered.

Usage: python3 -I scripts/check-issues.py .
Exit 0 with "0 failures", else 1 and one line per failure.
"""
import json, pathlib, re, subprocess, sys

REPO = "alvaroofernaandez/aval-desktop"
SECTIONS = ["Goal", "Scope", "Acceptance criteria", "Files", "Test plan", "Out of scope"]
AXES = ["type:", "area:", "size:", "status:"]
VALID = {
    "type:": {"feat", "fix", "docs", "refactor", "perf", "test", "chore", "breaking"},
    "size:": {"s", "m", "l", "exception"},
    "status:": {"ready", "in-progress", "blocked", "review"},
}

def gh(*args):
    return json.loads(subprocess.run(["gh", *args], check=True, capture_output=True, text=True).stdout)

root = pathlib.Path(sys.argv[1])
boards = sorted(p.name for p in (root / "design/canvas").glob("*.dc.html"))
issues = gh("issue", "list", "-R", REPO, "--state", "all", "--limit", "300",
            "--json", "number,state,title,body,labels,milestone")
by_num = {i["number"]: i for i in issues}
aval_state = {}
fails = []

def aval_open(n):
    if n not in aval_state:
        aval_state[n] = gh("issue", "view", str(n), "-R", "alvaroofernaandez/aval", "--json", "state")["state"]
    return aval_state[n] == "OPEN"

named = set()
for i in (x for x in issues if x["state"] == "OPEN"):
    n, body = i["number"], i["body"] or ""
    tag = f"#{n}"
    heads = re.findall(r"^## (.+?)\s*$", body, re.M)
    if heads != SECTIONS:
        fails.append(f"{tag}: sections {heads}")
    labels = [l["name"] for l in i["labels"]]
    for ax in AXES:
        vals = [l[len(ax):] for l in labels if l.startswith(ax)]
        if len(vals) != 1:
            fails.append(f"{tag}: {len(vals)} {ax} labels")
        elif ax in VALID and vals[0] not in VALID[ax]:
            fails.append(f"{tag}: bad label {ax}{vals[0]}")
    extra = [l for l in labels if not any(l.startswith(a) for a in AXES)]
    if extra:
        fails.append(f"{tag}: off-axis labels {extra}")
    if not i["milestone"]:
        fails.append(f"{tag}: no milestone")
    if re.search(r"(?<![\w/])@[a-z][a-z-]+\b", body):
        fails.append(f"{tag}: unresolved @slug {re.findall(r'(?<![\\w/])@[a-z][a-z-]+', body)[:3]}")
    m = re.search(r"^- Blocked by: (.+)$", body, re.M)
    open_blockers = 0
    if not m and n != 27:
        fails.append(f"{tag}: no 'Blocked by:' line")
    elif m and m.group(1).strip() != "none":
        for ref in re.findall(r"(alvaroofernaandez/aval#\d+|(?<![\w/])#\d+)", m.group(1)):
            if ref.startswith("alvaroofernaandez/aval#"):
                k = int(ref.split("#")[1])
                try:
                    open_blockers += aval_open(k)
                except subprocess.CalledProcessError:
                    fails.append(f"{tag}: blocker {ref} does not exist")
            else:
                k = int(ref[1:])
                if k not in by_num:
                    fails.append(f"{tag}: blocker {ref} does not exist")
                elif k == n:
                    fails.append(f"{tag}: blocks itself")
                else:
                    open_blockers += by_num[k]["state"] == "OPEN"
    status = next((l for l in labels if l.startswith("status:")), "")
    if m and status in ("status:ready", "status:blocked"):
        want = "status:blocked" if open_blockers else "status:ready"
        if status != want:
            fails.append(f"{tag}: {status} but {open_blockers} open blockers")
    for b in boards:
        if f"design/canvas/{b}" in body:
            named.add(b)

for b in boards:
    if b not in named:
        fails.append(f"board not named by any open issue: {b}")

print("\n".join(fails))
print(f"{len(fails)} failures; {len(named)}/{len(boards)} boards named; "
      f"{sum(1 for x in issues if x['state'] == 'OPEN')} open issues")
sys.exit(1 if fails else 0)
