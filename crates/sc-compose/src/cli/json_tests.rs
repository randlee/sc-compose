#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::super::Cli;

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "the flat table is an auditable exhaustive record of the public command matrix"
    )]
    fn command_json_capability_matrix_is_exhaustive() {
        let cases: &[(&[&str], bool)] = &[
            (&["sc-compose", "lint"], false),
            (&["sc-compose", "lint", "--json"], true),
            (&["sc-compose", "help"], false),
            (&["sc-compose", "help", "--json"], true),
            (&["sc-compose", "render"], false),
            (&["sc-compose", "render", "--json"], true),
            (&["sc-compose", "resolve"], false),
            (&["sc-compose", "resolve", "--json"], true),
            (&["sc-compose", "validate"], false),
            (&["sc-compose", "validate", "--json"], true),
            (&["sc-compose", "verify", "deployed.txt"], false),
            (&["sc-compose", "verify", "deployed.txt", "--json"], true),
            (
                &["sc-compose", "extract", "template.xml.j2", "rendered.xml"],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "extract",
                    "template.xml.j2",
                    "rendered.xml",
                    "--json",
                ],
                true,
            ),
            (&["sc-compose", "template-init", "template.txt"], false),
            (
                &["sc-compose", "template-init", "template.txt", "--json"],
                true,
            ),
            (
                &["sc-compose", "frontmatter-init", "--file", "template.txt"],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "frontmatter-init",
                    "--file",
                    "template.txt",
                    "--json",
                ],
                true,
            ),
            (&["sc-compose", "init"], false),
            (&["sc-compose", "init", "--json"], true),
            (&["sc-compose", "observability-health"], false),
            (&["sc-compose", "observability-health", "--json"], true),
            (&["sc-compose", "examples"], false),
            (&["sc-compose", "examples", "--json"], true),
            (&["sc-compose", "examples", "list"], false),
            (&["sc-compose", "examples", "list", "--json"], true),
            (&["sc-compose", "templates"], false),
            (&["sc-compose", "templates", "--json"], true),
            (&["sc-compose", "templates", "list"], false),
            (&["sc-compose", "templates", "list", "--json"], true),
            (&["sc-compose", "templates", "add", "pack"], false),
            (&["sc-compose", "templates", "add", "pack", "--json"], true),
            (&["sc-compose", "reports", "init"], false),
            (&["sc-compose", "reports", "init", "--json"], true),
            (
                &[
                    "sc-compose",
                    "reports",
                    "smoke",
                    "--fixture",
                    "fixture",
                    "--vars",
                    "vars",
                ],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "reports",
                    "smoke",
                    "--fixture",
                    "fixture",
                    "--vars",
                    "vars",
                    "--json",
                ],
                true,
            ),
            (
                &[
                    "sc-compose",
                    "reports",
                    "finalize",
                    "--report-id",
                    "id",
                    "--kind",
                    "kind",
                    "--entrypoint",
                    "report.html",
                ],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "reports",
                    "finalize",
                    "--report-id",
                    "id",
                    "--kind",
                    "kind",
                    "--entrypoint",
                    "report.html",
                    "--json",
                ],
                true,
            ),
            (
                &[
                    "sc-compose",
                    "reports",
                    "render-spec",
                    "--spec",
                    "spec.toml",
                ],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "reports",
                    "render-spec",
                    "--spec",
                    "spec.toml",
                    "--json",
                ],
                true,
            ),
            (&["sc-compose", "reports", "index"], false),
            (&["sc-compose", "reports", "index", "--json"], true),
            (&["sc-compose", "reports", "verify"], false),
            (&["sc-compose", "reports", "verify", "--json"], true),
            (&["sc-compose", "reports", "publish-manifest"], false),
            (
                &["sc-compose", "reports", "publish-manifest", "--json"],
                true,
            ),
            (
                &["sc-compose", "bead", "render", "--request", "request.json"],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "bead",
                    "render",
                    "--request",
                    "request.json",
                    "--json",
                ],
                true,
            ),
            (
                &[
                    "sc-compose",
                    "bead",
                    "validate",
                    "--request",
                    "request.json",
                ],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "bead",
                    "validate",
                    "--request",
                    "request.json",
                    "--json",
                ],
                true,
            ),
            (
                &[
                    "sc-compose",
                    "bead",
                    "preview-pour",
                    "--request",
                    "request.json",
                ],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "bead",
                    "preview-pour",
                    "--request",
                    "request.json",
                    "--json",
                ],
                true,
            ),
            (
                &["sc-compose", "bead", "pour", "--request", "request.json"],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "bead",
                    "preview-attach",
                    "--request",
                    "request.json",
                ],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "bead",
                    "preview-attach",
                    "--request",
                    "request.json",
                    "--json",
                ],
                true,
            ),
            (
                &["sc-compose", "bead", "attach", "--request", "request.json"],
                false,
            ),
            (
                &["sc-compose", "bead", "repour", "plan.j2", "--root", "bd-1"],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "bead",
                    "repour",
                    "plan.j2",
                    "--root",
                    "bd-1",
                    "--json",
                ],
                true,
            ),
            (
                &["sc-compose", "bead", "repour", "--request", "request.json"],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "bead",
                    "attach",
                    "--request",
                    "request.json",
                    "--json",
                ],
                true,
            ),
            (
                &[
                    "sc-compose",
                    "bead",
                    "pour",
                    "--request",
                    "request.json",
                    "--json",
                ],
                true,
            ),
            (
                &[
                    "sc-compose",
                    "report-render-many",
                    "--id",
                    "id",
                    "--glob",
                    "*.txt",
                    "--output-dir",
                    "out",
                ],
                false,
            ),
            (
                &[
                    "sc-compose",
                    "report-render-many",
                    "--id",
                    "id",
                    "--glob",
                    "*.txt",
                    "--output-dir",
                    "out",
                    "--json",
                ],
                true,
            ),
            (&["sc-compose", "report-catalog"], false),
            (&["sc-compose", "report-catalog", "--json"], true),
        ];

        for (args, expected) in cases {
            let cli = Cli::try_parse_from(*args).expect("valid CLI arguments");
            assert_eq!(
                cli.json, *expected,
                "unexpected JSON capability for {args:?}",
            );
        }
    }
    #[test]
    fn revision_flags_and_typed_root_parse_on_every_platform() {
        let cli = Cli::try_parse_from([
            "sc-compose",
            "bead",
            "repour",
            "plan.j2",
            "--root",
            "proj-1",
            "--dry-run",
            "--allow-uncommitted",
        ])
        .unwrap();
        let crate::cli::Command::Bead(args) = cli.command else {
            panic!("bead command")
        };
        let crate::cli::BeadSubcommand::Repour(args) = args.command else {
            panic!("repour")
        };
        assert_eq!(args.root.unwrap().get().unwrap().as_str(), "proj-1");
        assert!(args.dry_run && args.allow_uncommitted);
        Cli::try_parse_from([
            "sc-compose",
            "bead",
            "pour",
            "plan.j2",
            "--allow-uncommitted",
        ])
        .unwrap_err();
    }
}
