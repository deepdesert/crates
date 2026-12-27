//! Says of each AI program on this Mac whether somebody is signed in, which
//! models the plan has, and how much of it is used. It prints no name and no
//! address, and asking costs nothing.
//!
//! ```sh
//! cargo run -p mentat --example quotas
//! cargo run -p mentat --example quotas -- --links
//! ```
//!
//! With `--links` it starts a sign-in to another account of each program that
//! can have one, says where the link leads, and calls it off. Nobody is signed
//! in by it.

use futures_util::StreamExt;
use mentat::sign_in::{Step, sign_in};
use mentat::usage::until;
use mentat::{App, Provider, Tool, accounts, discard, here};
use std::path::PathBuf;
use time::OffsetDateTime;

#[tokio::main]
async fn main() {
    let links = std::env::args().any(|word| word == "--links");
    let folder = std::env::temp_dir().join(format!("mentat-{}", std::process::id()));
    let app = App::new("mentat", "mentat", env!("CARGO_PKG_VERSION"), &folder);
    for provider in Provider::ALL {
        match here(provider) {
            None => println!("{}: not on this Mac", provider.program_title()),
            Some(file) if links => link(provider, file, &app).await,
            Some(file) => look(Tool::new(provider, file, &app, None)).await,
        }
    }
    let _ = std::fs::remove_dir_all(folder);
}

async fn look(tool: Tool) {
    let name = tool.provider().program_title();
    let version = tool.version().await.unwrap_or_default();
    let Some(look) = tool.look().await else {
        println!("{name} {version}: did not answer");
        return;
    };
    if !look.login.signed_in {
        println!("{name} {version}: nobody is signed in");
        return;
    }
    let plan = look
        .login
        .plan
        .as_deref()
        .unwrap_or("a plan it did not name");
    println!("{name} {version}: signed in, on {plan}");
    for model in tool
        .models()
        .await
        .into_iter()
        .flatten()
        .filter(|m| !m.earlier)
    {
        let usual = if model.usual { ", the usual one" } else { "" };
        println!("  {}{usual}: {}", model.name, model.efforts.join(", "));
    }
    for limit in look.usage.iter().flat_map(|usage| &usage.limits) {
        let again = limit.resets_at.map_or(String::new(), |at| {
            format!(", starts again in {}", until(at, OffsetDateTime::now_utc()))
        });
        println!("  {}: {} % used{again}", limit.name, limit.used);
    }
}

async fn link(provider: Provider, file: PathBuf, app: &App) {
    let name = provider.program_title();
    if !provider.signs_in() {
        println!("{name}: a sign-in is not started from here");
        return;
    }
    let folder = accounts::new_folder();
    let tool = Tool::new(provider, file.clone(), app, Some(&folder));
    let mut steps = Box::pin(sign_in(tool));
    match steps.next().await {
        Some(Step::Link(link)) => {
            println!(
                "{name}: a link to {}",
                link.split('?').next().unwrap_or_default()
            );
        }
        other => println!("{name}: no link, {other:?}"),
    }
    drop(steps);
    let gone = discard(provider, Some(file), app.clone(), folder, false).await;
    println!("  called off, its folder deleted: {gone}");
}
