use std::path::Path;

use crate::cli::{DeactivateArgs, GlobalArgs, OutputFormat};
use crate::render::json_escape;

pub(crate) fn run(global: &GlobalArgs, args: DeactivateArgs) -> anyhow::Result<()> {
    if args.dry_run && args.restore {
        anyhow::bail!("deactivate accepts either `--dry-run` or `--restore`, not both");
    }
    if !args.dry_run && !args.restore {
        anyhow::bail!("deactivate requires either `--dry-run` or `--restore`");
    }

    match global.format.clone().unwrap_or(OutputFormat::Markdown) {
        OutputFormat::Json => println!("{}", render_deactivate_json(global, &args)),
        OutputFormat::Markdown => print!("{}", render_deactivate_markdown(global, &args)),
    }

    Ok(())
}

pub(crate) fn render_deactivate_markdown(global: &GlobalArgs, args: &DeactivateArgs) -> String {
    let mode = if args.dry_run { "dry-run" } else { "restore" };
    let scope = if args.global { "global" } else { "repo" };
    let repo = repo_display(global);
    let activation = args.activation.as_deref().unwrap_or("none");
    let strategy = args
        .strategy
        .as_ref()
        .map(|strategy| strategy.as_str())
        .unwrap_or("auto");

    format!(
        "\
# Deactivation

- status: pending
- message: deactivate command parsed successfully; implementation is pending
- agent: {agent}
- scope: {scope}
- repo: {repo}
- mode: {mode}
- activation: {activation}
- strategy: {strategy}
- global: {global_scope}
- local: {local}
- force: {force}
- remove_generated_policies: {remove_generated_policies}
- remove_index: {remove_index}
- smoke_test: {smoke_test}
",
        agent = args.agent.as_str(),
        global_scope = args.global,
        local = args.local,
        force = args.force,
        remove_generated_policies = args.remove_generated_policies,
        remove_index = args.remove_index,
        smoke_test = args.smoke_test,
    )
}

pub(crate) fn render_deactivate_json(global: &GlobalArgs, args: &DeactivateArgs) -> String {
    let mode = if args.dry_run { "dry-run" } else { "restore" };
    let scope = if args.global { "global" } else { "repo" };
    let repo = repo_display(global);
    let activation = args.activation.as_deref().unwrap_or("none");
    let strategy = args
        .strategy
        .as_ref()
        .map(|strategy| strategy.as_str())
        .unwrap_or("auto");

    format!(
        "{{\"command\":\"deactivate\",\"status\":\"pending\",\"message\":\"deactivate command parsed successfully; implementation is pending\",\"agent\":\"{}\",\"scope\":\"{}\",\"repo\":\"{}\",\"mode\":\"{}\",\"activation\":\"{}\",\"strategy\":\"{}\",\"global\":{},\"local\":{},\"force\":{},\"remove_generated_policies\":{},\"remove_index\":{},\"smoke_test\":{}}}",
        json_escape(args.agent.as_str()),
        json_escape(scope),
        json_escape(&repo),
        json_escape(mode),
        json_escape(activation),
        json_escape(strategy),
        args.global,
        args.local,
        args.force,
        args.remove_generated_policies,
        args.remove_index,
        args.smoke_test,
    )
}

fn repo_display(global: &GlobalArgs) -> String {
    global
        .repo
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .display()
        .to_string()
}
