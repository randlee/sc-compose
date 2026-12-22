# Phase ab findings audit

Pinned integration SHA: 97f4605058bfc3d209386db7d543ed68cfb6c42f (integrate/phase-ab). Inventory: `bd list --all -l phase-ab -l stage:finding -n 0` = 255 (closed 159, deferred 96).

Method: every closed finding's close reason parsed; each cited SHA checked with `git merge-base --is-ancestor <sha> HEAD` (all landed). Reasons citing a bead (.245, .202, .8.4.2) resolved to SHAs 41e151c9 and cc8e1a5d (both landed). Declined/duplicate rows verified to carry a reason. Source spot-checks only (FZ-15 guard at discovery.rs:70, from_error in contract.rs/error_json.rs); not every fix re-verified in source or by test run (no build slot).

## Closed
comp-phase-ab.12 | 3379fd14005a934390faeb1bc3ad10973debf319,72e5715bbd782c331c1d642dbfc5c0b91b24e555 | landed yes
comp-phase-ab.13 | 3379fd14005a934390faeb1bc3ad10973debf319,72e5715bbd782c331c1d642dbfc5c0b91b24e555 | landed yes
comp-phase-ab.14 | 3379fd14005a934390faeb1bc3ad10973debf319,72e5715bbd782c331c1d642dbfc5c0b91b24e555 | landed yes
comp-phase-ab.15 | rejected/ref | declined: no shared home for the adaptation; sc-compose-config and sc-composer may not depend on eac
comp-phase-ab.16 | 3379fd14005a934390faeb1bc3ad10973debf319,72e5715bbd782c331c1d642dbfc5c0b91b24e555 | landed yes
comp-phase-ab.17 | 3379fd14005a934390faeb1bc3ad10973debf319,72e5715bbd782c331c1d642dbfc5c0b91b24e555 | landed yes
comp-phase-ab.18 | 3379fd14005a934390faeb1bc3ad10973debf319,72e5715bbd782c331c1d642dbfc5c0b91b24e555 | landed yes
comp-phase-ab.19 | 3379fd14005a934390faeb1bc3ad10973debf319,72e5715bbd782c331c1d642dbfc5c0b91b24e555 | landed yes
comp-phase-ab.20 | 55ffe20c45df0d50f2030a2f497c512e77891f7e,1ab2f6e3 | landed yes
comp-phase-ab.21 | 55ffe20c45df0d50f2030a2f497c512e77891f7e,1ab2f6e3 | landed yes
comp-phase-ab.22 | 55ffe20c45df0d50f2030a2f497c512e77891f7e,1ab2f6e3 | landed yes
comp-phase-ab.23 | 55ffe20c45df0d50f2030a2f497c512e77891f7e,1ab2f6e3 | landed yes
comp-phase-ab.24 | 55ffe20c45df0d50f2030a2f497c512e77891f7e,1ab2f6e3 | landed yes
comp-phase-ab.25 | 55ffe20c45df0d50f2030a2f497c512e77891f7e,1ab2f6e3 | landed yes
comp-phase-ab.26 | 55ffe20c45df0d50f2030a2f497c512e77891f7e,1ab2f6e3 | landed yes
comp-phase-ab.27 | 55ffe20c45df0d50f2030a2f497c512e77891f7e,1ab2f6e3 | landed yes
comp-phase-ab.28 | 55ffe20c45df0d50f2030a2f497c512e77891f7e,1ab2f6e3 | landed yes
comp-phase-ab.30 | 50572ea9,71c24d86 | landed yes
comp-phase-ab.31 | 50572ea9,71c24d86 | landed yes
comp-phase-ab.33 | 5b85b178,4a1689a8 | landed yes
comp-phase-ab.34 | 5b85b178,4a1689a8 | landed yes
comp-phase-ab.35 | 5b85b178,4a1689a8 | landed yes
comp-phase-ab.36 | f29ea8d0,89cd1929,bfaf9061 | landed yes
comp-phase-ab.37 | f29ea8d0,89cd1929,bfaf9061 | landed yes
comp-phase-ab.40 | 1c2d5c91 | landed yes
comp-phase-ab.41 | 1c2d5c91 | landed yes
comp-phase-ab.42 | 8a11cd2923d346f083f7627186537d8204a0082a | landed yes
comp-phase-ab.43 | 8a11cd2923d346f083f7627186537d8204a0082a | landed yes
comp-phase-ab.44 | 8a11cd2923d346f083f7627186537d8204a0082a | landed yes
comp-phase-ab.45 | rejected/ref | declined: Removing arg_or saves 4 lines and edits 21 call sites; the helper states one rule once (ar
comp-phase-ab.46 | rejected/ref | declined: The closures carry distinct per-item argument ids (basic.rs:16,36,49), so folding them los
comp-phase-ab.48 | rejected/ref | declined: comp-8hhfm.2 rewrites this block of command_error.rs from Error::fields(); a second edit w
comp-phase-ab.49 | rejected/ref | declined: Earlier architect ruling: hostile-metaclass handling keeps a caller's code out of the erro
comp-phase-ab.52 | cc4d9589 | landed yes
comp-phase-ab.53 | 56fc2c79,ff3b6763 | landed yes
comp-phase-ab.54 | 1c2d5c91 | landed yes
comp-phase-ab.55 | 56fc2c79,ff3b6763 | landed yes
comp-phase-ab.56 | 1c2d5c91 | landed yes
comp-phase-ab.57 | cc4d9589 | landed yes
comp-phase-ab.58 | cc4d9589 | landed yes
comp-phase-ab.59 | cc4d9589 | landed yes
comp-phase-ab.60 | cc4d9589 | landed yes
comp-phase-ab.61 | rejected/ref | declined: Saves at most 6 lines in a frozen byte-output emitter (template_header.rs:18-54); not wort
comp-phase-ab.62 | 7c2e8e07 | landed yes
comp-phase-ab.63 | 56fc2c79,ff3b6763 | landed yes
comp-phase-ab.66 | c0b5cb9f6368ddb162d9839561b319c2387ac14c | landed yes
comp-phase-ab.67 | c0b5cb9f6368ddb162d9839561b319c2387ac14c | landed yes
comp-phase-ab.68 | c0b5cb9f6368ddb162d9839561b319c2387ac14c | landed yes
comp-phase-ab.69 | 4408da661125b22d11f2bb597eedfd254eeb7e3d | landed yes
comp-phase-ab.70 | rejected/ref | duplicate of comp-phase-ab.66
comp-phase-ab.71 | rejected/ref | declined: Premise is wrong: typed hints reach the output as details.hint_kinds (sc-compose-packs/tes
comp-phase-ab.72 | 4408da661125b22d11f2bb597eedfd254eeb7e3d | landed yes
comp-phase-ab.84 | c0b5cb9f6368ddb162d9839561b319c2387ac14c | landed yes
comp-phase-ab.85 | 3ff92f88 | landed yes
comp-phase-ab.86 | 4408da661125b22d11f2bb597eedfd254eeb7e3d | landed yes
comp-phase-ab.87 | 88c31002 | landed yes
comp-phase-ab.95 | c0b5cb9f6368ddb162d9839561b319c2387ac14c | landed yes
comp-phase-ab.96 | rejected/ref | duplicate: area covered by overage findings comp-phase-ab.40-.63 (do not re-file)
comp-phase-ab.97 | rejected/ref | duplicate: area covered by overage findings comp-phase-ab.40-.63 (do not re-file)
comp-phase-ab.98 | rejected/ref | duplicate: area covered by overage findings comp-phase-ab.40-.63 (do not re-file)
comp-phase-ab.99 | rejected/ref | duplicate: area covered by overage findings comp-phase-ab.40-.63 (do not re-file)
comp-phase-ab.100 | 4408da661125b22d11f2bb597eedfd254eeb7e3d | landed yes
comp-phase-ab.101 | 4408da661125b22d11f2bb597eedfd254eeb7e3d | landed yes
comp-phase-ab.102 | 4408da661125b22d11f2bb597eedfd254eeb7e3d | landed yes
comp-phase-ab.103 | 4408da661125b22d11f2bb597eedfd254eeb7e3d | landed yes
comp-phase-ab.104 | 4408da661125b22d11f2bb597eedfd254eeb7e3d | landed yes
comp-phase-ab.110 | 227bd62e | landed yes
comp-phase-ab.112 | 227bd62e | landed yes
comp-phase-ab.114 | 227bd62e | landed yes
comp-phase-ab.116 | 28ea7fde | landed yes
comp-phase-ab.119 | rejected/ref | fixed by comp-phase-ab.245; diff checked against the finding
comp-phase-ab.120 | add2cdbf | landed yes
comp-phase-ab.121 | 28ea7fde | landed yes
comp-phase-ab.122 | 28ea7fde | landed yes
comp-phase-ab.124 | 76eb5cfb | landed yes
comp-phase-ab.126 | 56fc2c79,ff3b6763 | landed yes
comp-phase-ab.128 | 227bd62e | landed yes
comp-phase-ab.130 | 227bd62e | landed yes
comp-phase-ab.132 | 227bd62e | landed yes
comp-phase-ab.136 | rejected/ref | declined: A test may go only with a covering test; no other test checks each pack template for unfil
comp-phase-ab.139 | rejected/ref | declined: comp-8hhfm.2's designed human_text takes show_allowed_roots, so the flag stays in use.
comp-phase-ab.140 | c0b5cb9f6368ddb162d9839561b319c2387ac14c | landed yes
comp-phase-ab.141 | 04f5c370 | landed yes
comp-phase-ab.142 | 76eb5cfb | landed yes
comp-phase-ab.145 | 04f5c370 | landed yes
comp-phase-ab.156 | 08b7b2eb | landed yes
comp-phase-ab.159 | 08b7b2eb | landed yes
comp-phase-ab.160 | rejected/ref | declined: from_code, internal and usage are the constructors callers across the workspace use; renam
comp-phase-ab.161 | 08b7b2eb | landed yes
comp-phase-ab.163 | 08b7b2eb | landed yes
comp-phase-ab.165 | 08b7b2eb | landed yes
comp-phase-ab.167 | rejected/ref | declined: Cannot occur in shipped code: every catalog's empty_hints test fails on an empty row hint 
comp-phase-ab.168 | rejected/ref | declined: The beads warning carries details and recovery that the plain diagnostic drops (error_json
comp-phase-ab.169 | 08b7b2eb | landed yes
comp-phase-ab.170 | rejected/ref | declined: Unsafe: execute_graph_revision rewrites Pour to PreviewRepour (execute.rs:168) before the 
comp-phase-ab.171 | rejected/ref | declined: No lines saved and no measured cost; five small parses of one request happen once per comm
comp-phase-ab.172 | rejected/ref | fixed by comp-phase-ab.202; diff checked against the finding
comp-phase-ab.174 | rejected/ref | fixed by comp-phase-ab.245; diff checked against the finding
comp-phase-ab.177 | rejected/ref | declined: v1.9.0 wire fields and the complete document are both contract (.11); there is no Field-to
comp-phase-ab.179 | rejected/ref | fixed by comp-phase-ab.8.4.2: the exception builder and its callers are gone from bindings/python/sr
comp-phase-ab.180 | 8a11cd2923d346f083f7627186537d8204a0082a | landed yes
comp-phase-ab.182 | 7c2e8e07 | landed yes
comp-phase-ab.183 | 8a11cd2923d346f083f7627186537d8204a0082a | landed yes
comp-phase-ab.184 | 7c2e8e07 | landed yes
comp-phase-ab.185 | rejected/ref | fixed: the stub comment now says compose returns ScError
comp-phase-ab.186 | 7c2e8e07 | landed yes
comp-phase-ab.203 | rejected/ref | declined: Schema location only; the docs tooling reads schemas/catalog-1.json at the root path the 1
comp-phase-ab.206 | rejected/ref | declined: Cause's fields are the typed view of the same nested error, built together at error.rs:307
comp-phase-ab.215 | rejected/ref | fixed by comp-phase-ab.245; diff checked against the finding
comp-phase-ab.226 | rejected/ref | fixed by comp-phase-ab.245; diff checked against the finding
comp-phase-ab.229 | c0b5cb9f6368ddb162d9839561b319c2387ac14c | landed yes
comp-phase-ab.230 | c0b5cb9f6368ddb162d9839561b319c2387ac14c | landed yes
comp-phase-ab.231 | c0b5cb9f6368ddb162d9839561b319c2387ac14c | landed yes
comp-phase-ab.233 | c0b5cb9f6368ddb162d9839561b319c2387ac14c | landed yes
comp-phase-ab.259 | c0b5cb9f | landed yes
comp-phase-ab.260 | rejected/ref | declined: the premise is wrong. No caller matches the message text. Both callers (source_entry.rs:85
comp-phase-ab.261 | rejected/ref | declined: the failure cannot occur. json_to_py only receives values already in JSON form (string-key
comp-phase-ab.262 | fc4ffa44a542978a3fc4d2d58e4f56c45628a580 | landed yes
comp-phase-ab.263 | rejected/ref | declined: The renderers read different inputs. Receipt diagnostics carry only the serialised documen
comp-phase-ab.264 | rejected/ref | declined: The header check (parser.rs:72) picks the pass that declares the variable, and tests pin t
comp-phase-ab.265 | c0b5cb9f | landed yes
comp-phase-ab.267 | d604039f | landed yes
comp-phase-ab.268 | 1dcfe8c9 | landed yes
comp-phase-ab.269 | 4e62fba1 | landed yes
comp-phase-ab.270 | 4e62fba1 | landed yes
comp-phase-ab.271 | 1dcfe8c9 | landed yes
comp-phase-ab.272 | 76126dd3 | landed yes
comp-phase-ab.273 | 1dcfe8c9 | landed yes
comp-phase-ab.274 | 1dcfe8c9 | landed yes
comp-phase-ab.275 | 4e62fba1 | landed yes
comp-phase-ab.276 | 1dcfe8c9 | landed yes
comp-phase-ab.277 | 1dcfe8c9 | landed yes
comp-phase-ab.278 | 1dcfe8c9 | landed yes
comp-phase-ab.279 | 76126dd3 | landed yes
comp-phase-ab.280 | 76126dd3 | landed yes
comp-phase-ab.281 | 76126dd3 | landed yes
comp-phase-ab.282 | 76126dd3 | landed yes
comp-phase-ab.283 | 76126dd3 | landed yes
comp-phase-ab.284 | d604039f | landed yes
comp-phase-ab.285 | 1dcfe8c9 | landed yes
comp-phase-ab.286 | 4e62fba1 | landed yes
comp-phase-ab.287 | 1dcfe8c9 | landed yes
comp-phase-ab.288 | 76126dd3 | landed yes
comp-phase-ab.289 | 76126dd3 | landed yes
comp-phase-ab.290 | rejected/ref | declined: same as 1.9.0. JSON has a negative zero, and no record requires JSON and YAML to render -0
comp-phase-ab.291 | 1dcfe8c9 | landed yes
comp-phase-ab.292 | rejected/ref | declined: same as 1.9.0. The text comes from the caller's own arguments and files, and no record req
comp-phase-ab.293 | 1dcfe8c9 | landed yes
comp-phase-ab.294 | 76126dd3 | landed yes
comp-phase-ab.295 | 76126dd3 | landed yes
comp-phase-ab.296 | 76126dd3 | landed yes
comp-phase-ab.297 | 76126dd3 | landed yes
comp-phase-ab.298 | rejected/ref | declined: needs an exception class whose name cannot be encoded; no real caller produces it.
comp-phase-ab.299 | rejected/ref | declined: needs a list subclass that reports a false length; the memory reservation is made inside P
comp-phase-ab.300 | 921c9f39 | landed yes
comp-phase-ab.301 | rejected/ref | declined: Style only. expansion.rs:101, 108 and 129 build the tuple correctly and source_location_te
comp-phase-ab.302 | rejected/ref | declined: The row already covers it: a required file that is not there is a failed I/O operation and
comp-phase-ab.303 | 921c9f39 | landed yes
comp-phase-ab.304 | rejected/ref | declined: No wrong result, and the finding itself removes 0 lines. The parse rejects bad syntax and 

## Not closed: deferred, labelled phase-ac-carry (fix not landed; owner-deferred)
comp-phase-ab.47 | carried | B-6 important bindings/python/src/config.rs:19-42 and crates/sc-compose/src/config_context
comp-phase-ab.50 | carried | B-9 minor crates/sc-compose-config/src/lib.rs:177 and crates/sc-composer/src/types.rs:297:
comp-phase-ab.64 | carried | B-1 important docs/plans/phase-v/anchor-runs: 138,704 lines of plan-gate judge output for 
comp-phase-ab.65 | carried | B-2 important sc-composer/details.rs:236-248 + sc-compose-packs/lib.rs:34-43: one hint-to-
comp-phase-ab.73 | carried | B-1 important .github/scripts/check_rc_python_compat.py:1-42: check_rc_python_compat.py is
comp-phase-ab.74 | carried | B-2 important .github/scripts/release_artifacts.py:763-830: verify-readme-version / sync-r
comp-phase-ab.75 | carried | B-3 important .github/scripts/go_release.py:234-243: the 'read the manifest committed at a
comp-phase-ab.76 | carried | B-4 important .github/scripts/worker_result.py:76-135: manifest and worker-result schemas 
comp-phase-ab.77 | carried | B-5 important .github/scripts/publication_inventory.py:109-129: previous-publication looku
comp-phase-ab.78 | carried | B-6 important .github/scripts/release_artifacts.py:348-352: reading a Cargo package versio
comp-phase-ab.79 | carried | B-7 minor .github/scripts/release_manifest.py:283-290: a dead guard and a repeated conditi
comp-phase-ab.80 | carried | B-8 minor .github/scripts/release_manifest.py:643-682: network lookup and publication chec
comp-phase-ab.81 | carried | B-9 minor .github/scripts/check_publish_plan.py:16-19; run-consumer-preflight.sh:15-18; re
comp-phase-ab.82 | carried | B-10 minor .github/scripts/install_uniffi_bindgen_go.py:44-58: two separate bounded retry 
comp-phase-ab.83 | carried | B-11 minor .github/scripts/check_publish_plan.py:1-117: two kit scripts that this reposito
comp-phase-ab.88 | carried | A-2 important plugins/sc-publish/.github/scripts/publication_inventory.py:62-66: library e
comp-phase-ab.89 | carried | B-1 minor plugins/sc-publish/.github/scripts: five copies of read-manifest-at-git-ref and 
comp-phase-ab.90 | carried | B-2 minor plugins/sc-publish/.github/scripts/release_artifacts.py:391-399: _python_matrix_
comp-phase-ab.91 | carried | B-3 minor plugins/sc-publish/.github/scripts/release_artifacts.py:839-977: 24 argparse sub
comp-phase-ab.92 | carried | B-4 minor plugins/sc-publish/.github/scripts/release_python.py:31-46: continuity and non-c
comp-phase-ab.93 | carried | B-5 minor plugins/sc-publish/.github/scripts/npm_release.py:197-213: failure envelope buil
comp-phase-ab.94 | carried | A-3 minor plugins/sc-publish/.github/scripts/release-preflight-docli.sh:36: generate_scrip
comp-phase-ab.105 | carried | B-12 important .github/scripts/go_native_module.py:180-248: the Go target matrix is derive
comp-phase-ab.106 | carried | B-13 minor .github/scripts/setup_sc_lint_managed.py:13: bootstrap subprocess has no timeou
comp-phase-ab.107 | carried | B-14 minor .github/scripts/test_install_uniffi_bindgen_go.py:9: test sits outside tests/ s
comp-phase-ab.111 | carried | B-2 minor sc-compose-packs/src/catalog.rs:25-48,83-84: suggest parses every example templa
comp-phase-ab.113 | carried | B-1 important sc-compose-config/load.rs:25-58,60-69 + sc-composer/path_utils.rs:114-157: t
comp-phase-ab.115 | carried | B-2 minor sc-compose-config/load.rs:152-175 + lib.rs:265-267: FileUnreadable message embed
comp-phase-ab.117 | carried | B-1 minor bindings/sc-composer-beads-python/src/lib.rs:27-131: ScError pyclass, Fail enum 
comp-phase-ab.123 | carried | A-1 important sc-compose/commands/dispatch.rs:94: observe_command logs success from Result
comp-phase-ab.125 | carried | A-2 minor sc-compose/commands/compose.rs:225 + compose_output.rs:201 + bead.rs:181: three 
comp-phase-ab.127 | carried | A-3 important sc-compose/render_request/mode.rs:26,40 + verify.rs:66 + template_init.rs:36
comp-phase-ab.129 | carried | A-4 minor sc-compose/commands/workspace.rs:15-17: .expect() on prompts_dir.parent() in pro
comp-phase-ab.131 | carried | B-1 important sc-compose/commands/reports/{mod.rs:5-24,publish.rs:22-34,render.rs:31-43,sc
comp-phase-ab.133 | carried | B-2 important sc-compose/observer_impl.rs:15-72,394-440: runtime validation and fallback m
comp-phase-ab.134 | carried | B-7 minor sc-compose-packs/src/catalog.rs:58: sample.is_file() turns a permission or symli
comp-phase-ab.135 | carried | B-3 minor sc-compose/observer_impl.rs:75-90 + dispatch.rs:80-105 + main.rs:157-166: Comman
comp-phase-ab.137 | carried | B-4 minor sc-compose/commands/{extract.rs:74,examples.rs:10,templates.rs:11,dispatch.rs:10
comp-phase-ab.138 | carried | A-2 minor sc-compose-packs/src/lib.rs:13: StoreKind is public although docs/architecture.m
comp-phase-ab.143 | carried | B-2 minor sc-compose-reports/error.rs:29-36 + reporting/scaffold.rs:29-35: write() re-impl
comp-phase-ab.144 | carried | A-1 important sc-compose-reports/reporting/output/metadata.rs:26 and publish_manifest/writ
comp-phase-ab.146 | carried | B-3 minor sc-compose-config/lib.rs:345-347 + load.rs:362-399: the log-root precedence (SC_
comp-phase-ab.147 | carried | B-4 minor sc-compose-reports/reporting/templates.rs:31-60: resolve_template_selector and r
comp-phase-ab.148 | carried | B-4 important sc-compose-config/load.rs:341-348 + bindings/python/src/packs.rs:98: SC_COMP
comp-phase-ab.149 | carried | B-5 minor sc-compose-reports/reporting/catalog.rs:46-57 and templates.rs:90-93: catalog TO
comp-phase-ab.151 | carried | B-6 minor sc-compose-reports/reporting/scaffold.rs:28,48: scaffold checks exists() then cr
comp-phase-ab.152 | carried | A-2 minor sc-compose-reports/reporting/init.rs:111, spec.rs:167,191, source_entry.rs:109-1
comp-phase-ab.153 | carried | A-1 important sc-compose-config/load.rs:288-300 vs 313-327: a wrong-typed higher-layer roo
comp-phase-ab.154 | carried | A-3 minor sc-compose-reports/reporting/index.rs:86-90: ReportVerifyResult.verified_count i
comp-phase-ab.155 | carried | B-7 minor sc-compose-reports/reporting/render_many.rs:220-225: every source entry clones t
comp-phase-ab.158 | carried | B-6 minor bindings/sc-composer-beads-python/src/lib.rs:576,direct.rs:35: default render_by
comp-phase-ab.162 | carried | B-1 important sc-composer-beads/graph/repour.rs:371-418: append_field_changes re-derives e
comp-phase-ab.164 | carried | B-2 minor sc-composer-beads/graph/repour.rs:48-50: conflict() is a one-line pass-through o
comp-phase-ab.166 | carried | B-3 minor sc-composer-beads/request.rs:229-247: lexical path normalisation written again; 
comp-phase-ab.173 | carried | A-1 minor sc-composer-beads/runner.rs:388-391: output-limit errors are also recognised by 
comp-phase-ab.175 | carried | A-2 minor sc-composer-beads/render.rs:221-258: bounded retry loop with real-clock sleep (5
comp-phase-ab.176 | carried | A-3 important sc-composer-beads/render.rs:119-123: a compose_variables key that is not a v
comp-phase-ab.178 | carried | B-8 minor sc-composer-beads/relation_rules.rs:183-235: a second hand-written placeholder l
comp-phase-ab.181 | carried | B-2 minor sc-compose-py/packs.rs:82-104: store() rebuilds what sc_compose_config::load_fro
comp-phase-ab.187 | carried | B-W5.5 important sc-composer/lint_operations.rs:202: The core library writes a JSON artifa
comp-phase-ab.188 | carried | B-W5.6 important sc-composer/lint_operations.rs:180: Typed findings and diagnostics are se
comp-phase-ab.189 | carried | B-W5.7 minor sc-composer/lint_operations.rs:115: RepositoryLintOutcome spells 'pass', 'fai
comp-phase-ab.190 | carried | B-W5.9 minor sc-composer/frontmatter/model.rs:140: Declared<T> with its present flag, Defa
comp-phase-ab.191 | carried | B-W5.11 important sc-composer/template_header.rs:58: Hand-written YAML scalar quoting (sca
comp-phase-ab.192 | carried | B-W5.12 minor sc-composer/details.rs:165: error_location and error_column are exported (li
comp-phase-ab.193 | carried | B-W5.13 minor sc-composer/include.rs:115: A public wrapper over source_location_at that on
comp-phase-ab.194 | carried | B-W5.14 minor sc-composer/renderer.rs:510: template_render_error (line 485) repeats the sa
comp-phase-ab.195 | carried | B-W5.15 minor sc-composer/template_init.rs:162: The 'missing' and 'unavailable' branches b
comp-phase-ab.196 | carried | B-W5.16 minor sc-composer/verify.rs:132: The name has just been checked to be one of BUILT
comp-phase-ab.197 | carried | A-W5.17 important sc-composer/validation/state.rs:214: The core library reads process envi
comp-phase-ab.198 | carried | A-W5.18 important sc-composer/path_utils.rs:86: template_ext::is_j2_template treats the su
comp-phase-ab.199 | carried | A-W5.20 minor sc-composer/json_strict.rs:33: The duplicate key is encoded into a serde err
comp-phase-ab.200 | carried | B-W5.21 important sc-composer/extract/raw.rs:37: XML, JSON, YAML and TOML extraction cap i
comp-phase-ab.201 | carried | B-W5.22 minor sc-composer/sc-lint.toml:4: The only limit is per file
comp-phase-ab.205 | carried | B-8 important sc-compose-reports/path_utils.rs:60: normalize_relative_path returns Result<
comp-phase-ab.207 | carried | B-9 important sc-compose-reports/reporting/output/layout.rs:10: validated_report_root repe
comp-phase-ab.208 | carried | B-10 important sc-compose-reports/reporting/publish_manifest/files.rs:39: artifact validat
comp-phase-ab.209 | carried | B-11 important sc-compose-reports/reporting/render_many.rs:196: serialize-pretty, map erro
comp-phase-ab.210 | carried | B-12 important sc-compose-reports/reporting/path.rs:6: canonicalize-and-map-to-io-error ap
comp-phase-ab.211 | carried | B-13 minor sc-compose-reports/reporting/catalog.rs:20: three hand-written Serialize impls 
comp-phase-ab.212 | carried | B-14 minor sc-compose-reports/reporting/templates.rs:201: panel_body_text is a second copy
comp-phase-ab.213 | carried | B-9 important sc-composer-beads/revision.rs:58 + execute.rs:93-94,169-183: GraphRevisionOp
comp-phase-ab.214 | carried | B-15 minor sc-compose-reports/reporting/spec.rs:244: error path for converting Vec<String>
comp-phase-ab.216 | carried | B-16 minor sc-compose-reports/lib.rs:33: ReportsSmokeOptions splits ComposePolicy into thr
comp-phase-ab.217 | carried | B-11 minor sc-composer-beads/graph.rs:432: changed() rebuilds what Progress.applied alread
comp-phase-ab.218 | carried | B-17 minor sc-compose-reports/lib.rs:49: reports_init, reports_smoke and reports_render_sp
comp-phase-ab.219 | carried | B-12 minor sc-composer-beads/paths.rs:60 + runner.rs:75: one path substitution written thr
comp-phase-ab.220 | carried | B-13 minor sc-composer-beads/graph.rs:724 + snapshot.rs:119: output-path error built, read
comp-phase-ab.221 | carried | B-14 important sc-composer-beads/snapshot.rs:17-127 + render.rs:163-182 + direct.rs:150-21
comp-phase-ab.222 | carried | B-15 minor sc-composer-beads/direct.rs:497 + pour.rs:29-50: bd where --json run, status-ch
comp-phase-ab.223 | carried | B-16 minor sc-composer-beads/direct.rs:440,354-355 + relation_rules.rs:95-98: the formula 
comp-phase-ab.224 | carried | B-17 minor sc-composer-beads/relation_rules.rs:59 + execute.rs:497-498: the 'under working
comp-phase-ab.225 | carried | B-18 minor sc-composer-beads/contract.rs:189: three public parse entry points; parse_reque
comp-phase-ab.227 | carried | A-5 minor sc-composer-beads/render.rs:49-73: bd-render non-strict path builds the render c
comp-phase-ab.228 | carried | A-6 minor sc-composer-beads/runner.rs:187: bd invocations have no deadline or cancellation
comp-phase-ab.232 | carried | B-1 minor docs/plans/phase-aa: 962 lines of pour request JSON, DAG html and a 475 KB bead 
