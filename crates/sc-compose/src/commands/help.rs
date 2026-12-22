use crate::CommandError;
use crate::cli::HelpArgs;
use crate::commands::emit;
use crate::exit_codes;
use crate::help_topics;

pub(crate) fn run_help(
    args: &HelpArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    if let Some(topic) = args.topic.as_deref().filter(|_| !args.list) {
        if let Some(manual) = help_topics::find(topic) {
            return emit(
                context,
                &serde_json::json!({ "topic": topic, "manual": manual }),
                &[],
                exit_codes::SUCCESS,
                || {
                    crate::checked_print!("{manual}");
                    Ok(())
                },
            );
        }

        let valid_topics = help_topics::topic_names().join(", ");
        return Err(CommandError::new(
            sc_composer::codes::err_config_help_topic_not_found(topic, &valid_topics),
        ));
    }

    let topics = help_topics::topic_names();
    emit(
        context,
        &serde_json::json!({ "topics": topics }),
        &[],
        exit_codes::SUCCESS,
        || {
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
            Ok(())
        },
    )
}
