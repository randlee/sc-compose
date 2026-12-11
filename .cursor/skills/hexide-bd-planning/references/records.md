# Records: looking up any REQ, NFR or ADR id

Every agent reading or citing record ids uses hexide-bd's single Raptor database for both atm-bd (REQ-ABT, REQ-ABL, ...) and hexide-bd (REQ-HXB, NFR-HXB, ...). Never read another repository's record Markdown directly.

`.sc/raptor/records.db` is generated, ignored and not committed. Rebuild whenever either repository's records change; write the imported atm-bd revision next to judge evidence.

```bash
R=<raptor checkout, branch integration/judge-jev, with .venv>
P=$R/.venv/bin/python
A=<atm-bd checkout: develop, or the branch whose records you cite>
D=.sc/raptor/records.db
$P $R/scripts/extract.py --project-root "$A" --output <tmp>/atm-bd.json       # must print "issues": 0
$P $R/scripts/extract.py --project-root .    --output <tmp>/hexide-bd.json    # must print "issues": 0
$P $R/scripts/load_sqlite.py <tmp>/atm-bd.json    "$D"
$P $R/scripts/load_sqlite.py <tmp>/hexide-bd.json "$D"
$P $R/scripts/raptor_query.py list --db "$D"
$P $R/scripts/raptor_query.py get REQ-ABT-0010 REQ-HXB-0001 --db "$D"
```

Look up records: `$P $R/scripts/raptor_query.py get <id> --db .sc/raptor/records.db`.

Import atm-bd from develop; for records or definitions cited from an open atm-bd PR, import its branch and name its revision.
