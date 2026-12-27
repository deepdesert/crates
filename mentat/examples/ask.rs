//! Has Claude Code or Codex answer a question, with the login it has on this
//! Mac. It can look things up on the web, and nothing else. The answer uses some
//! of the plan.
//!
//! ```sh
//! cargo run -p mentat --example ask -- claude "What is a mentat?"
//! cargo run -p mentat --example ask -- codex "What is a mentat?"
//! ```

use futures_util::StreamExt;
use mentat::chat::{Ask, Said, Setup, open};
use mentat::{App, Provider, Tool, here};
use std::io::Write;

#[tokio::main]
async fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [who, question] = words.as_slice() else {
        eprintln!("Name the program, claude or codex, and then ask the question in quotes.");
        return;
    };
    let named = |provider: &Provider| provider.as_str() == who && provider.can_answer();
    let Some(provider) = Provider::ALL.into_iter().find(named) else {
        eprintln!("{who} cannot answer here. Name claude or codex.");
        return;
    };
    let Some(file) = here(provider) else {
        eprintln!("{} is not on this Mac.", provider.program_title());
        return;
    };
    let folder = std::env::temp_dir().join(format!("mentat-{}", std::process::id()));
    let app = App::new("mentat", "mentat", env!("CARGO_PKG_VERSION"), &folder);
    let setup = Setup {
        briefing: "You answer in a terminal. Use plain words and at most three sentences."
            .to_string(),
        ..Setup::default()
    };
    let (ask, asks) = tokio::sync::mpsc::unbounded_channel();
    let mut answer = Box::pin(open(Tool::new(provider, file, &app, None), setup, asks));
    let _ = ask.send(Ask::Question(question.clone()));
    while let Some(said) = answer.next().await {
        let ends = said.ends();
        match said {
            Said::Words(words) => {
                print!("{words}");
                let _ = std::io::stdout().flush();
            }
            Said::Step(step) => println!("[{step:?}]"),
            Said::Failed(why) => println!("{why}"),
            _ => println!(),
        }
        if ends {
            break;
        }
    }
    drop(answer);
    let _ = std::fs::remove_dir_all(folder);
}
