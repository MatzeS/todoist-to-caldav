use anyhow::Result;
use clap::{Parser, Subcommand};
use icalendar::{Component, Todo};
use std::path::PathBuf;
use todoist_to_caldav::{caldav::CalDav, todoist::Todoist};

#[derive(Subcommand, Debug, Clone)]
enum Command {
    /// Pull tasks from Todoist and save them to JSON output file.
    Pull { output: PathBuf },

    /// Push tasks from JSON input file to CalDAV.
    Push { input: PathBuf },

    /// Pull tasks from Todoist and push them to CalDAV.
    Transfer,
}

#[derive(Parser, Debug, Clone)]
struct Args {
    #[arg(long, env = "TODOIST_API_TOKEN")]
    todoist_api_token: String,

    #[arg(long, env = "CALDAV_BASE_URL")]
    caldav_base_url: String,

    #[arg(long, env = "CALDAV_COLLECTION_URL")]
    caldav_collection_url: String,

    #[arg(long, env = "CALDAV_USERNAME")]
    caldav_username: Option<String>,

    #[arg(long, env = "CALDAV_PASSWORD")]
    caldav_password: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv()?;

    let args = Args::parse();

    // Load  tasks
    let tasks = {
        if let Command::Push { ref input } = args.command {
            let reader = std::fs::File::open(input)?;
            serde_json::from_reader(reader)?
        } else {
            let mut todoist = Todoist::new(args.todoist_api_token.as_str());
            let tasks = todoist.get_all_tasks().await?;
            println!("In total loaded {} tasks from Todoist API.", tasks.len());
            tasks
        }
    };

    // Store tasks
    if let Command::Pull { ref output } = args.command {
        // let writer = std::fs::File::create(output)?;
        // serde_json::to_writer(writer, &tasks)?;
    } else {
        let mut caldav = CalDav::new(
            args.caldav_base_url.as_str(),
            args.caldav_collection_url.as_str(),
            args.caldav_username.as_deref(),
            args.caldav_password.as_deref(),
        )
        .await?;
        let length = tasks.len();
        for (index, t) in tasks.into_iter().enumerate() {
            // 63r74xXqq6PqFhp3.ics
            let Some(ref due) = t.due else {
                continue;
            };

            if !due.is_recurring {
                continue;
            }
            if t.content != "Kleinigkeiten abarbeiten" {
                continue;
            }

            println!("{}", t.content);

            let mut t: Todo = t.try_into()?;
            let uid = format!("{}-rec-fix2", t.get_uid().unwrap());
            t.uid(&uid);
            caldav.add_task(t).await?;
            println!("{}/{}", index, length);
        }
    }

    Ok(())
}
