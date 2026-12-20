use crate::analytics::AnalyticsPeriod;
use crate::application::Application;
use crate::audio::{TerminalBell, notify_session_completion};
use crate::focus_session::{FocusSession, SessionKind, SessionStatus};
use crate::project::ProjectPriority;
use crate::tui;
use chrono::{Duration, Utc};
use clap::{Parser, Subcommand, ValueEnum};
use std::error::Error;
use uuid::Uuid;

#[derive(Debug, Parser)]
#[command(name = "focus", version, about = "A terminal productivity tracker")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    Tui,
    Projects {
        #[command(subcommand)]
        action: ProjectCommand,
    },
    Categories {
        #[command(subcommand)]
        action: CategoryCommand,
    },
    Tasks {
        #[command(subcommand)]
        action: TaskCommand,
    },
    Settings {
        #[command(subcommand)]
        action: SettingsCommand,
    },
    Session {
        #[command(subcommand)]
        action: SessionCommand,
    },
    Stats {
        #[arg(long, default_value_t = 7)]
        days: u32,
    },
}

#[derive(Debug, Subcommand)]
enum ProjectCommand {
    List,
    Create {
        #[arg(long)]
        name: String,
    },
    Archive {
        #[arg(long)]
        id: Uuid,
    },
    SetPriority {
        #[arg(long)]
        id: Uuid,
        #[arg(long, value_enum)]
        priority: PriorityArg,
    },
}

#[derive(Debug, ValueEnum, Clone, Copy)]
enum PriorityArg {
    Critical,
    High,
    Medium,
    Low,
}

impl From<PriorityArg> for ProjectPriority {
    fn from(value: PriorityArg) -> Self {
        match value {
            PriorityArg::Critical => Self::Critical,
            PriorityArg::High => Self::High,
            PriorityArg::Medium => Self::Medium,
            PriorityArg::Low => Self::Low,
        }
    }
}

#[derive(Debug, Subcommand)]
enum CategoryCommand {
    List {
        #[arg(long)]
        project: Uuid,
    },
    Create {
        #[arg(long)]
        project: Uuid,
        #[arg(long)]
        name: String,
    },
    Rename {
        #[arg(long)]
        id: Uuid,
        #[arg(long)]
        name: String,
    },
}

#[derive(Debug, Subcommand)]
enum TaskCommand {
    List {
        #[arg(long)]
        project: Option<Uuid>,
    },
    Create {
        #[arg(long)]
        category: Uuid,
        #[arg(long)]
        title: String,
        #[arg(long)]
        description: Option<String>,
    },
    Complete {
        #[arg(long)]
        id: Uuid,
    },
    Reopen {
        #[arg(long)]
        id: Uuid,
    },
}

#[derive(Debug, Subcommand)]
enum SettingsCommand {
    Show,
    Set {
        #[arg(long)]
        focus_minutes: u32,
        #[arg(long)]
        short_break_minutes: u32,
        #[arg(long)]
        long_break_minutes: u32,
        #[arg(long)]
        sessions_until_long_break: u32,
        #[arg(long, action = clap::ArgAction::Set, default_value_t = true)]
        sound_enabled: bool,
    },
}

#[derive(Debug, Subcommand)]
enum SessionCommand {
    StartFocus {
        #[arg(long)]
        task: Uuid,
    },
    StartBreak {
        #[arg(value_enum)]
        kind: BreakKind,
    },
    StartNextBreak,
    Pause,
    Resume,
    Cancel,
    Status,
}

#[derive(Debug, ValueEnum, Clone, Copy)]
enum BreakKind {
    Short,
    Long,
}

impl From<BreakKind> for SessionKind {
    fn from(value: BreakKind) -> Self {
        match value {
            BreakKind::Short => Self::ShortBreak,
            BreakKind::Long => Self::LongBreak,
        }
    }
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    let mut application = Application::open_app_data()?;
    match cli.command {
        None | Some(Command::Tui) => tui::run(&mut application)?,
        Some(command) => run_command(&mut application, command)?,
    }
    Ok(())
}

fn run_command(application: &mut Application, command: Command) -> Result<(), Box<dyn Error>> {
    match command {
        Command::Tui => tui::run(application)?,
        Command::Projects { action } => match action {
            ProjectCommand::List => {
                for project in application.list_projects()? {
                    let status = if project.is_archived() {
                        "archived"
                    } else {
                        "active"
                    };
                    println!(
                        "{}\t{}\t{:?}\t{}",
                        project.id(),
                        project.name(),
                        project.priority(),
                        status
                    );
                }
            }
            ProjectCommand::Create { name } => {
                let (id, name) = application.create_project(&name)?;
                println!("Created project {name} ({id})");
            }
            ProjectCommand::Archive { id } => {
                application.archive_project(id)?;
                println!("Archived project {id}");
            }
            ProjectCommand::SetPriority { id, priority } => {
                application.set_project_priority(id, priority.into())?;
                println!("Updated project priority");
            }
        },
        Command::Categories { action } => match action {
            CategoryCommand::List { project } => {
                for category in application.list_categories_for_project(project)? {
                    println!("{}\t{}", category.id(), category.name());
                }
            }
            CategoryCommand::Create { project, name } => {
                let id = application.create_category(project, &name)?;
                println!("Created category {} ({id})", name.trim());
            }
            CategoryCommand::Rename { id, name } => {
                application.rename_category(id, &name)?;
                println!("Renamed category {id}");
            }
        },
        Command::Tasks { action } => match action {
            TaskCommand::List { project } => {
                for task in application.list_tasks(project)? {
                    let status = if task.is_completed() { "done" } else { "todo" };
                    println!(
                        "{}\t[{}]\t{}\t{}",
                        task.id(),
                        status,
                        task.title(),
                        task.description().unwrap_or("")
                    );
                }
            }
            TaskCommand::Create {
                category,
                title,
                description,
            } => {
                let id = application.create_task(category, &title, description.as_deref())?;
                println!("Created task {} ({id})", title.trim());
            }
            TaskCommand::Complete { id } => {
                application.complete_task(id)?;
                println!("Completed task {id}");
            }
            TaskCommand::Reopen { id } => {
                application.reopen_task(id)?;
                println!("Reopened task {id}");
            }
        },
        Command::Settings { action } => match action {
            SettingsCommand::Show => print_settings(application.settings()?),
            SettingsCommand::Set {
                focus_minutes,
                short_break_minutes,
                long_break_minutes,
                sessions_until_long_break,
                sound_enabled,
            } => {
                let settings = crate::settings::Settings::new(
                    focus_minutes,
                    short_break_minutes,
                    long_break_minutes,
                    sessions_until_long_break,
                    sound_enabled,
                )?;
                application.save_settings(&settings)?;
                print_settings(settings);
            }
        },
        Command::Session { action } => match action {
            SessionCommand::StartFocus { task } => {
                let id = application.start_focus_session(task)?;
                println!("Started focus session {id}");
            }
            SessionCommand::StartBreak { kind } => {
                let id = application.start_break_session(kind.into())?;
                println!("Started break session {id}");
            }
            SessionCommand::StartNextBreak => {
                let id = application.start_next_break_session()?;
                println!("Started next break session {id}");
            }
            SessionCommand::Pause => {
                application.pause_session()?;
                println!("Paused active session");
            }
            SessionCommand::Resume => {
                application.resume_session()?;
                println!("Resumed active session");
            }
            SessionCommand::Cancel => {
                application.cancel_session()?;
                println!("Cancelled active session");
            }
            SessionCommand::Status => {
                let session = application.current_session()?;
                print_session(session.as_ref());
                if session
                    .as_ref()
                    .is_some_and(|session| session.status() == SessionStatus::Completed)
                {
                    notify_session_completion(application.settings()?, &TerminalBell)?;
                }
            }
        },
        Command::Stats { days } => {
            if days == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "--days must be greater than zero",
                )
                .into());
            }
            let end = Utc::now();
            let start = end - Duration::days(i64::from(days));
            let period = AnalyticsPeriod::new(start, end)
                .map_err(|error| std::io::Error::other(format!("{error:?}")))?;
            let summary = application.summarize(period)?;
            println!("Period: last {days} days");
            println!(
                "Task completion events: {}",
                summary.completed_task_events()
            );
            println!(
                "Completed focus sessions: {}",
                summary.completed_focus_sessions()
            );
            println!(
                "Planned focus minutes: {}",
                summary.planned_focus_seconds() / 60
            );
        }
    }
    Ok(())
}

fn print_settings(settings: crate::settings::Settings) {
    println!("Focus: {} minutes", settings.focus_minutes());
    println!("Short break: {} minutes", settings.short_break_minutes());
    println!("Long break: {} minutes", settings.long_break_minutes());
    println!(
        "Sessions until long break: {}",
        settings.sessions_until_long_break()
    );
    println!(
        "Sound: {}",
        if settings.sound_enabled() {
            "on"
        } else {
            "off"
        }
    );
}

fn print_session(session: Option<&FocusSession>) {
    match session {
        Some(session) => {
            let remaining = session.remaining_seconds(Utc::now());
            println!(
                "{:?} {:?}: {:02}:{:02} remaining",
                session.kind(),
                session.status(),
                remaining / 60,
                remaining % 60
            );
        }
        None => println!("No active session"),
    }
}

#[cfg(test)]
mod tests;
