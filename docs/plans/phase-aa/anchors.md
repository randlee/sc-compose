# Phase aa anchors (locked by Rand, 2026-12-18)

- **ANC-001** One general error tool: libraries and ATM use the same sc-error crate, and ATM receives sc-composer errors as its own error type with no conversion.
  - Quote: "I am thinking this would be a general error tool. that way when sc-composer crate is used in atm, we could have atm use the same tool and it would pick up sc-composer errors as well as it's own."
  - Check: every library's public error is sc_error::Error (alias); no From/conversion impl between library error types exists

- **ANC-002** Each error is written once, in one error_codes! row; enums, code lists, class matches and stub lists are generated from or read through those rows.
  - Quote: "wouldn't a macro allow the errors to be written once and the supporting infrastructure generated?"
  - Check: grep finds each wire code string defined in exactly one error_codes! row; the .pyi parity test passes

- **ANC-003** sc-error moves into the sc-observability repository when Logger::log_error is built there; it stays a separate crate.
  - Quote: "moving the crate into the sc-observability repository"
  - Check: sc-error has no dependency on sc-observability; no library or wheel depends on sc-observability

- **ANC-004** Error handling is consistent: the same failure reports the same code, class, exit status and Python exception from every surface.
  - Quote: "an efficient design proposal that will have maximum impact w/ respect to code maintainence and consistent error handling following https://github.com/randlee/hexide principals"
  - Check: adapter tests: CLI exit and wheel exception derive from one class table each

- **ANC-005** Code is reduced through a more efficient architecture, proven by a measured prototype before implementation.
  - Quote: "you are trying to remove code without making architecture more efficient"
  - Check: wave-1 prototype go/no-go = tests, pinned-bd real-bd suite and the v1.9.0 contract fixture pass; per-crate line counts reported, not a stop condition; no crate exceeds its plan.toml cap

- **ANC-006** The phase-z follow-ups are part of this phase.
  - Quote: "the 4 follow-up's should be included in a /hexide-bd phase-<next>"
  - Check: comp-ciq8l, comp-p2i9j, comp-gy4re, comp-hnh2v.2 are wave-1 beads
  - Amended 2026-12-19 (Rand, "Agree"): comp-gy4re and comp-hnh2v.2 are related to this phase, not wave-1 beads; comp-ciq8l and comp-p2i9j landed on develop. The original quote and check above stand as written.

- **ANC-007** The release is a minor version bump.
  - Quote: "we will do a minor++ version bump for sc-compoe repo"
  - Check: workspace version 1.10.0; no crate major bump

- **ANC-008** Nothing merges unless lint, tests and CI are green and no known bug remains.
  - Quote: "We can't release software with known bugs"
  - Check: landing PR CI green; just lint with windows scope passes; no open defect finding

- **ANC-009** sc-error is the one standard for error codes across all of Rand's repositories: its API names nothing repo-specific, so any repo adopts it without changes to sc-error.
  - Quote: "I look at this tool and ending discussions about how error codes are handled across all repos."
  - Check: grep of crates/sc-error finds no sc-compose, composer, beads or ATM names; sc-error has no dependencies
