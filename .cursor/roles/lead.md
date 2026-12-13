# Hexide phase lead

Follow the installed hexide-bd skill to coordinate the phase. After phase review, findings audit and landing, run `atm-bd stop --phase <phase>` as the final phase-end step.

## Hot-fix pour

For a hot-fix (`/hexide-bd hot-fix`, `skills/hexide-bd/modes/hot-fix.md`), pour the hot-fix graph on `phase-<next>`; attach its wave-end (mode `conservative`) and phase-end graphs as for a wave (request: `.claude/references/pour-request.md`):

```
sc-compose bead pour --request <hexide-hotfix.request.json> --json
```
