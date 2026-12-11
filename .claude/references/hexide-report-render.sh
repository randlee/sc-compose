#!/bin/sh
# Render a hexide report page with sc-compose: one hexide-wave-report.xhtml.j2 panel per
# hexide-report.schema.json file, wrapped by hexide-wave-report.html.j2.
# Usage (in the reports folder): sh hexide-report-render.sh <out.html> <title> <report.json>...
# Panels render in argument order: list the architect's JSON last.
# For out = index.html each row links to its wave page (wave-<n>/x.json -> hexide-wave-<n>-report.html).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=$(pwd)/$1 title=$2
shift 2
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
n=0
for file in "$@"; do
  n=$((n + 1))
  id=$(printf 'panel-%03d' "$n")
  jq --arg id "$id" '. + {copy_json: tojson, panel_id: $id}' "$file" >"$tmp/$id.json"
  (cd "$tmp" && sc-compose render --root "$here" --strict --check-render \
    --file "$here/hexide-wave-report.xhtml.j2" --var-file "$id.json" --output "$id.xhtml")
done
for panel in "$tmp"/panel-*.xhtml; do jq -Rs . "$panel"; done | jq -s . >"$tmp/sections.json"
phase=null
[ "$(basename "$out")" = index.html ] && [ -f phase.json ] && phase=$(cat phase.json)
jq -n --arg title "$title" --arg index "$(basename "$out")" --argjson phase "$phase" --slurpfile sections "$tmp/sections.json" '
  {title: $title, phase: $phase, sections: $sections[0], rows: [foreach inputs as $r (0; . + 1;
    (input_filename | split("/") | if length > 1 then .[-2] else "phase" end) as $wave
    | {label: "\($wave) \($r.reviewer)", findings: (if ($r.triage // [] | length) > 0 then ($r.triage | length) else ($r.findings | length) end), outcome: ((if ($r.triage // [] | length) > 0 then [$r.triage[] | {fix: "fixed"}[.call] // .call] else [$r.findings[] | (.outcome // "open") | split(" ")[0] | rtrimstr(":")] end) | reduce .[] as $o ({}; .[$o] += 1)), fix_beads: ([$r.triage[]? | .fix_bead // "" | select(. != "")] | unique | length), net_line_delta: $r.net_line_delta,
       over_limit: ([$r.crates[] | select(.lines > .limit) | .crate] | join(", ")),
       href: (if $index == "index.html" and ($wave | startswith("wave-"))
              then "hexide-\($wave)-report.html" else "#panel-\(. | tostring | ("00" + .) | .[-3:])" end)})]}' \
  "$@" >"$tmp/page.json"
cd "$tmp" # sc-compose writes .sc-compose/logs to its cwd; keep them out of the reports folder
sc-compose render --root "$here" --strict --check-render \
  --file "$here/hexide-wave-report.html.j2" --var-file page.json --output "$out"
