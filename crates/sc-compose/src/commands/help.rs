use anyhow::anyhow;
use sc_composer::DiagnosticCode;

use crate::CommandError;
use crate::cli::HelpArgs;
use crate::exit_codes;
use crate::help_topics;
use crate::print_json;

pub(crate) fn run_help(
    args: &HelpArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    if let Some(topic) = args.topic.as_deref().filter(|_| !args.list) {
        if let Some(manual) = help_topics::find(topic) {
            if context.json {
                print_json(
                    Some(context),
                    serde_json::json!({ "topic": topic, "manual": manual }),
                    Vec::new(),
                )?;
            } else {
                crate::checked_print!("{manual}");
            }
            return Ok(exit_codes::SUCCESS);
        }

        let valid_topics = help_topics::topic_names().join(", ");
        return Err(CommandError::usage_with_code_and_hints(
            anyhow!("unknown manual topic `{topic}`; valid topics: {valid_topics}"),
            DiagnosticCode::ErrConfigHelpTopicNotFound,
            vec![sc_composer::RecoveryHint::new(
                sc_composer::RecoveryHintKind::RunCommand {
                    command: "sc-compose help --list".to_owned(),
                },
            )],
        ));
    }

    let topics = help_topics::topic_names();
    if context.json {
        print_json(
            Some(context),
            serde_json::json!({ "topics": topics }),
            Vec::new(),
        )?;
    } else {
        if !args.list {
            crate::checked_println!("Available manual topics:");
        }
        for topic in topics {
            if args.list {
                crate::checked_println!("{topic}");
            } else {
                crate::checked_println!("  {topic}");
            }
        }
    }
    Ok(exit_codes::SUCCESS)
}
