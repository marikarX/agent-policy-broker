use std::path::Path;

use crate::cli::{ActivateArgs, GlobalArgs, OutputFormat};
use crate::render::json_escape;

pub(crate) fn run(global: &GlobalArgs, args: ActivateArgs) -> anyhow::Result<()> {
    if args.dry_run && args.write {
        anyhow::bail!("activate accepts either `--dry-run` or `--write`, not both");
    }
    if !args.dry_run && !args.write {
        anyhow::bail!("activate requires either `--dry-run` or `--write`");
    }

    match global.format.clone().unwrap_or(OutputFormat::Markdown) {
        OutputFormat::Json => println!("{}", render_activate_json(global, &args)),
        OutputFormat::Markdown => print!("{}", render_activate_markdown(global, &args)),
    }

    Ok(())
}

pub(crate) fn render_activate_markdown(global: &GlobalArgs, args: &ActivateArgs) -> String {
    let mode = if args.dry_run { "dry-run" } else { "write" };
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
# Activation

- status: pending
- message: activate command parsed successfully; implementation is pending
- agent: {agent}
- scope: {scope}
- repo: {repo}
- mode: {mode}
- activation: {activation}
- strategy: {strategy}
- global: {global_scope}
- local: {local}
- force: {force}
- force_track_bootstrap: {force_track_bootstrap}
- archive_existing: {archive_existing}
- smoke_test: {smoke_test}
",
        agent = args.agent.as_str(),
        global_scope = args.global,
        local = args.local,
        force = args.force,
        force_track_bootstrap = args.force_track_bootstrap,
        archive_existing = args.archive_existing,
        smoke_test = args.smoke_test,
    )
}

pub(crate) fn render_activate_json(global: &GlobalArgs, args: &ActivateArgs) -> String {
    let mode = if args.dry_run { "dry-run" } else { "write" };
    let scope = if args.global { "global" } else { "repo" };
    let repo = repo_display(global);
    let activation = args.activation.as_deref().unwrap_or("none");
    let strategy = args
        .strategy
        .as_ref()
        .map(|strategy| strategy.as_str())
        .unwrap_or("auto");

    format!(
        "{{\"command\":\"activate\",\"status\":\"pending\",\"message\":\"activate command parsed successfully; implementation is pending\",\"agent\":\"{}\",\"scope\":\"{}\",\"repo\":\"{}\",\"mode\":\"{}\",\"activation\":\"{}\",\"strategy\":\"{}\",\"global\":{},\"local\":{},\"force\":{},\"force_track_bootstrap\":{},\"archive_existing\":{},\"smoke_test\":{}}}",
        json_escape(args.agent.as_str()),
        json_escape(scope),
        json_escape(&repo),
        json_escape(mode),
        json_escape(activation),
        json_escape(strategy),
        args.global,
        args.local,
        args.force,
        args.force_track_bootstrap,
        args.archive_existing,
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
