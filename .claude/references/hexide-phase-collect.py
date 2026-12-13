"""Collect a phase summary (phase.json) for the hexide report index from beads, git and sc-lint.

Usage (in the reports folder, phase-<x>/):
  python3 hexide-phase-collect.py --repo <repo> --beads <dir with .beads> --phase <x>
      --plan docs/plans/phase-<x>/plan.toml --intent docs/plans/phase-<x>/intent.md
      --base <phase base sha> [--sc-lint-cwd <dir>] [--notes notes.json]
Wave points are each wave-<n>/*.json frozen_head; final is origin/integrate/phase-<x>.
--points base:<sha> w1:<sha> ... final:<sha> replaces all of them (reports written before frozen_head was required).
Everything is read from the sources; nothing is estimated. Missing data stays absent.
"""

import argparse, collections, textwrap, datetime as dt, json, re, subprocess, tomllib
from pathlib import Path

ap = argparse.ArgumentParser()
for a in ("--repo", "--beads", "--phase", "--plan", "--intent"):
    ap.add_argument(a, required=True)
ap.add_argument("--base")
ap.add_argument("--points", nargs="+")
ap.add_argument("--sc-lint-cwd")
ap.add_argument("--notes")
ap.add_argument("--pr")
ap.add_argument("--out", default="phase.json")
A = ap.parse_args()
REPO, PH = Path(A.repo), A.phase


def sh(*cmd, cwd=None, ok=False):
    r = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True)
    if r.returncode and not ok:
        raise SystemExit(f"{' '.join(cmd)}: {r.stderr[:400]}")
    return r.stdout


def git(*a):
    return sh("git", *a, cwd=REPO, ok=True)


def ts(s):
    return dt.datetime.fromisoformat(s.replace("Z", "+00:00")) if s else None


def hours(a, b):
    return round((b - a).total_seconds() / 3600, 1) if a and b else 0.0


# A hot-fix has no plan.toml or intent.md: both read as empty.
plan = tomllib.loads(
    (REPO / A.plan).read_text()
    if (REPO / A.plan).exists()
    else git("show", f"HEAD:{A.plan}")
)
intent = git("show", f"HEAD:{A.intent}")
beads = {
    b["id"]: b
    for b in json.loads(
        sh("bd", "list", "--all", "--json", "--limit", "0", cwd=A.beads)
    )
}
waves = {w["n"]: w for w in plan.get("waves", [])}
# Wave roots: plan [beads] waves, in wave order; else the phase file's [plugin] root (hot-fix).
cfg = REPO / ".atm-bd" / f"phase-{PH}.toml"
root = cfg.exists() and tomllib.loads(cfg.read_text())["plugin"]["root"]
order = plan.get("beads", {}).get("waves") or [root]
roots = {r: n for n, r in enumerate(order, start=1)}
epic = f"run-phase-{PH}"


def wave_of(i):
    seen = 0
    while i and seen < 12:
        if i in roots:
            return roots[i]
        if i == epic:
            return 0
        i = (beads.get(i) or {}).get("parent")
        seen += 1
    return None


phase_beads = {i: wave_of(i) for i in beads if wave_of(i) is not None}

# Status history: one row per (bead, status, assignee) with first/last time seen.
hist = collections.defaultdict(list)
prefixes = sorted({re.sub(r"\..*", "", i) for i in phase_beads})
for p in prefixes:
    q = "select id,status,assignee,min(commit_date) f,max(commit_date) l from dolt_history_issues"
    q += f" where id = '{p}' or id like '{p}.%' group by id,status,assignee"
    rows = json.loads(sh("bd", "sql", q, "--json", cwd=A.beads, ok=True) or "[]")
    if isinstance(rows, list):
        for r in rows:
            if r["id"] in phase_beads:
                hist[r["id"]].append(r)


def stage(b):
    i, labels = b["id"], b.get("labels") or []
    if "stage:finding" in labels or "quality_wave_review-f" in i:
        return "finding"
    if i.endswith("hexide_wave_triage"):
        return "triage"
    if i.endswith("quality_wave_review"):
        return "qa"
    if "hexide_wave_review" in i:
        return "review"
    for s in ("dev", "fix", "review", "triage", "qa", "land"):
        if f"stage:{s}" in labels:
            return s
    if b.get("issue_type") == "decision":
        return "decision"
    return "dev"


bars, agent_h, blocked = [], collections.Counter(), collections.defaultdict(float)
for i, w in phase_beads.items():
    b = beads[i]
    st = stage(b)
    if st == "finding":
        continue
    start = ts(b.get("started_at")) or min(
        (ts(r["f"]) for r in hist[i] if r["status"] == "in_progress"), default=None
    )
    end = ts(b.get("closed_at"))
    who = b.get("assignee") or next(
        (r["assignee"] for r in hist[i] if r["assignee"]), None
    )
    if start and end and who:
        bars.append(dict(bead=i, agent=who, stage=st, wave=w, start=start, end=end))
        if st in ("dev", "fix"):
            agent_h[who] += hours(start, end)
    for r in hist[i]:
        if r["status"] == "blocked":
            blocked[w] += hours(ts(r["f"]), ts(r["l"]))

# Waves: dev start, review start, triage close.
wrows = []
for n in sorted(waves):
    mine = [x for x in bars if x["wave"] == n]
    if not mine:
        continue
    s, e = min(x["start"] for x in mine), max(x["end"] for x in mine)
    rv = [x["start"] for x in mine if x["stage"] in ("review", "qa")]
    tr = [x["end"] for x in mine if x["stage"] == "triage"]
    dv = sum(hours(x["start"], x["end"]) for x in mine if x["stage"] in ("dev", "fix"))
    wrows.append(
        {
            "wave": n,
            "deliverables": ", ".join(waves[n].get("deliverables", [])) or "fix-only",
            "start": s.strftime("%m-%d %H:%M"),
            "end": e.strftime("%m-%d %H:%M"),
            "wall_h": hours(s, e),
            "dev_h": round(dv, 1),
            "freeze_to_triage_h": hours(min(rv), max(tr)) if rv and tr else "",
            "blocked_h": round(blocked.get(n, 0.0), 1),
        }
    )

# Gantt geometry (px), one row per agent.
t0 = min(x["start"] for x in bars)
t1 = max(x["end"] for x in bars)
span = max((t1 - t0).total_seconds(), 1)
W = 900
agents = sorted({x["agent"] for x in bars})
rows = [{"agent": a, "y": 20 + 24 * k} for k, a in enumerate(agents)]
gantt = {"width": W + 140, "height": 24 * len(agents) + 40, "rows": rows}
gantt["ticks"], gantt["bars"] = [], []
for x in bars:
    gantt["bars"].append(
        {
            "x": 140 + round(W * (x["start"] - t0).total_seconds() / span, 1),
            "w": max(2, round(W * (x["end"] - x["start"]).total_seconds() / span, 1)),
            "y": 22 + 24 * agents.index(x["agent"]),
            "stage": x["stage"],
            "label": f"{x['bead']} ({x['stage']}, {hours(x['start'], x['end'])} h)",
        }
    )
h = t0.replace(minute=0, second=0)
while h <= t1:
    if h >= t0 and h.hour % 3 == 0:
        gantt["ticks"].append(
            {
                "x": 140 + round(W * (h - t0).total_seconds() / span, 1),
                "label": h.strftime("%d %Hh"),
            }
        )
    h += dt.timedelta(hours=1)

# Crate sizes at each point (sc-lint production lines) and limits.
if A.points:
    points = [p.split(":", 1) for p in A.points]
else:
    if not A.base:
        raise SystemExit("--base or --points is required")
    points = [["base", A.base]]
    for wd in sorted(Path(".").glob("wave-*"), key=lambda d: int(d.name.split("-")[1])):
        heads = {
            json.loads(f.read_text()).get("frozen_head") for f in wd.glob("*.json")
        } - {None, ""}
        if len(heads) != 1:
            raise SystemExit(
                f"{wd}: frozen_head values {sorted(heads)}; need exactly one, else pass --points"
            )
        points.append([f"w{wd.name.split('-')[1]}", heads.pop()])
    final = sh("git", "rev-parse", f"origin/integrate/phase-{PH}", cwd=REPO)
    points.append(["final", final.strip()])
sizes = {}
for name, sha in points:
    wt = Path(f"/tmp/hexide-collect-{name}")
    git("worktree", "add", "-q", "--detach", str(wt), sha)
    venv = Path(A.sc_lint_cwd or REPO) / ".sc-lint" / "venv"
    if venv.exists():
        (wt / ".sc-lint").mkdir(exist_ok=True)
        if not (wt / ".sc-lint" / "venv").exists():
            (wt / ".sc-lint" / "venv").symlink_to(venv)
    cmd = "sc-lint lint line-counts --root . --config sc-lint.toml --json".split()
    totals = json.loads(sh(*cmd, cwd=wt))["data"]["crate_totals"]
    sizes[name] = {r["crate"]: r["prod"] for r in totals}
    git("worktree", "remove", "--force", str(wt))
limits = {r["crate"]: r.get("target") for r in plan.get("reduce", [])}
limits.update(
    {
        k: v.get("target")
        for k, v in plan.get("budget", {}).items()
        if isinstance(v, dict) and "crate" not in v and k != "removed"
    }
)
crates = sorted({c for s in sizes.values() for c in s} | set(limits))
crate_rows = [
    {
        "crate": c,
        "limit": limits.get(c, ""),
        "sizes": [sizes[n].get(c, "") for n, _ in points],
        "delta": (sizes[points[-1][0]].get(c, 0) or 0)
        - (sizes[points[0][0]].get(c, 0) or 0),
    }
    for c in crates
]
total = {n: sum(sizes[n].values()) for n, _ in points}

# Growth contributors: src lines per crate per bead id from commit subjects, base..final.
contrib = collections.defaultdict(lambda: collections.Counter())
rng = f"{points[0][1]}..{points[-1][1]}"
log = sh(
    "git",
    "log",
    "--no-merges",
    "--format=@%s",
    "--numstat",
    rng,
    "--",
    "crates",
    cwd=REPO,
)
bead = None
for line in log.splitlines():
    if line.startswith("@"):
        m = re.match(r"@(run-[\w.-]+?):", line)
        bead = m.group(1) if m else line[1:60]
    elif line.strip():
        a, d, path = line.split("\t")
        if a == "-" or "/tests/" in path or not path.endswith(".rs"):
            continue
        c = path.split("/")[1]
        contrib[c][bead] += int(a) - int(d)
growth = []
for r in crate_rows:
    top = contrib[r["crate"]].most_common(1)
    if r["delta"] > 0 or top:
        grow = [(k, v) for k, v in contrib[r["crate"]].items() if v > 0]
        grow.sort(key=lambda kv: -kv[1])
        growth.append(
            {
                "crate": r["crate"],
                "delta": r["delta"],
                "top_growth": ", ".join(f"{k} (+{v})" for k, v in grow[:3]),
                "top_title": textwrap.shorten(
                    (beads.get(grow[0][0]) or {}).get("title", ""),
                    90,
                    placeholder="",
                    break_on_hyphens=False,
                )
                if grow
                else "",
            }
        )

# Findings: reviewer signal, repeats, fix verification, caused-by (blame).
site = Path(".")
fam = collections.defaultdict(collections.Counter)
locs, verify, caused = [], collections.Counter(), collections.Counter()


def reports(wdir):  # names the wave-end steps write
    return sorted(wdir.glob("hexide_wave_review_*.json")) + sorted(
        wdir.glob("quality_wave_review.json")
    )


LOC = re.compile(r"([\w./{}*-]+\.\w+):(\d+)(?:[-–,](\d+))?")
for wdir in sorted(site.glob("wave-*")):
    w = int(wdir.name.split("-")[1])
    frozen = None
    for p in reports(wdir):
        n = "quality" if p.name.startswith("quality") else "review"
        d = json.loads(p.read_text())
        frozen = d.get("frozen_head") or frozen
        for f in d["findings"]:
            title = (beads.get(f["id"]) or {}).get("title", "")
            code = re.search(r"\b([A-Z]{2,5}(?:-[A-Z]{1,3})?)-?F?\d{3}\b", title)
            family = (
                "hexide-bd-reviewer"
                if n == "review"
                else (code.group(1) if code else "quality-mgr")
            )
            o = (f.get("outcome") or "open").split()[0].rstrip(":")
            fam[family][o] += 1
            fam[family]["total"] += 1
            m = LOC.search(f.get("location", ""))
            if m:
                lo, hi = int(m.group(2)), int(m.group(3) or m.group(2))
                locs.append((w, m.group(1), lo, max(lo, hi), f["id"]))
                if o == "fixed":
                    sha = (f["outcome"].split() + ["", ""])[1]
                    ok = re.fullmatch(r"[0-9a-f]{7,40}", sha)
                    files = git("show", "--name-only", "--format=", sha) if ok else ""
                    hit = any(
                        m.group(1).split("/")[-1] in x for x in files.splitlines()
                    )
                    verify[
                        "fix touches file" if hit else "fix does not touch file"
                    ] += 1
                if frozen:
                    bl = git(
                        "blame", "-l", "-L", f"{lo},{lo}", frozen, "--", m.group(1)
                    )
                    if bl:
                        subj = git(
                            "log", "-1", "--format=%s", bl.split()[0].lstrip("^")
                        )
                        mm = re.match(r"(run-[\w.-]+?):", subj)
                        caused[mm.group(1) if mm else "pre-phase or unlabelled"] += 1
reviewers = [
    {
        "reviewer": k,
        "findings": c["total"],
        "fixed": c["fixed"],
        "declined": c["declined"],
        "duplicate": c["duplicate"],
        "decline_rate": f"{round(100 * c['declined'] / c['total'])}%"
        if c["total"]
        else "",
    }
    for k, c in sorted(fam.items(), key=lambda kv: -kv[1]["total"])
]
repeats = []
for i, a in enumerate(locs):
    for b in locs[i + 1 :]:
        if b[0] > a[0] and a[1] == b[1] and a[2] <= b[3] and b[2] <= a[3]:
            repeats.append(
                {
                    "file": a[1],
                    "first": f"wave {a[0]} {a[4]}",
                    "again": f"wave {b[0]} {b[4]}",
                }
            )

# Phase PR: pr_url on the phase-end create_pr bead (--pr for phases that predate it).
meta = [
    (beads[i].get("metadata") or {}) for i in phase_beads if i.endswith("create_pr")
]
url = A.pr or next(
    (m["pr_url"] for m in meta if isinstance(m, dict) and m.get("pr_url")), ""
)
pr = [{"url": url, "number": url.rstrip("/").rsplit("/", 1)[-1]}] if url else []
fixes = [x for x in bars if x["stage"] == "fix"]
allf = [
    f
    for w in sorted(site.glob("wave-*"))
    for p in reports(w)
    for f in json.loads(p.read_text())["findings"]
]
rows = []
for line in intent.splitlines():
    m = re.match(r"\|\s*(H\d+)\s*\|\s*(.*?)\s*\|\s*(.*?)\s*\|\s*(.*?)\s*\|", line)
    if m:
        wn = next(
            (n for n, w in waves.items() if m.group(1) in w.get("deliverables", [])), ""
        )
        what = re.sub(r"\*\*|`", "", m.group(2))
        rows.append({"id": m.group(1), "what": what, "wave": wn})
notes = json.loads(Path(A.notes).read_text()) if A.notes else {}
for r in rows:
    r["status"] = notes.get(r["id"], "")
out = {
    "phase": PH,
    "pr": pr[0] if pr else None,
    "base": points[0][1],
    "final": points[-1][1],
    "start": t0.strftime("%Y-%m-%d %H:%M UTC"),
    "end": t1.strftime("%Y-%m-%d %H:%M UTC"),
    "wall_h": hours(t0, t1),
    "headline": {
        "prod_base": total[points[0][0]],
        "prod_final": total[points[-1][0]],
        "prod_delta": total[points[-1][0]] - total[points[0][0]],
        "dev_hours": round(sum(agent_h.values()), 1),
        "findings": len(allf),
        "fixed": sum(1 for f in allf if (f.get("outcome") or "").startswith("fixed")),
        "fix_beads": len(fixes),
    },
    "deliverables": rows,
    "agents": [{"agent": a, "dev_h": round(v, 1)} for a, v in agent_h.most_common()],
    "waves": wrows,
    "points": [n for n, _ in points],
    "crates": crate_rows,
    "totals": [total[n] for n, _ in points],
    "growth": growth,
    "reviewers": reviewers,
    "repeats": repeats[:40],
    "verify": dict(verify),
    "caused": [
        {
            "bead": k,
            "findings": v,
            "title": textwrap.shorten(
                (beads.get(k) or {}).get("title", ""),
                80,
                placeholder="",
                break_on_hyphens=False,
            ),
        }
        for k, v in caused.most_common(10)
    ],
    "gantt": gantt,
}
Path(A.out).write_text(json.dumps(out, indent=1, default=str) + "\n")
print(json.dumps(out["headline"]), len(bars), "bars", len(rows), "deliverables")
