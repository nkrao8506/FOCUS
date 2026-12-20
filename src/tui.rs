use crate::application::{Application, ApplicationError};
use crate::audio::{TerminalBell, notify_session_completion};
use crate::category::Category;
use crate::category_service::CategoryServiceError;
use crate::focus_session::{FocusSession, SessionStatus};
use crate::focus_session_service::FocusSessionServiceError;
use crate::project::{Project, ProjectPriority};
use crate::project_service::ProjectServiceError;
use crate::settings::Settings;
use crate::task::Task;
use crate::task_service::TaskServiceError;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use std::error::Error;
use std::io;
use std::time::Duration;
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pane {
    Projects,
    Tasks,
}

enum InputMode {
    Normal,
    ProjectName(String),
    TaskTitle(String),
    TaskCategory {
        title: String,
        categories: Vec<Category>,
        selected: usize,
    },
    ConfirmArchive {
        project_id: Uuid,
        project_name: String,
    },
    TimerSettings {
        focus_minutes: String,
        short_break_minutes: String,
        long_break_minutes: String,
        sessions_until_long_break: String,
        sound_enabled: bool,
        selected: usize,
        editing: bool,
    },
}

struct UiState {
    pane: Pane,
    selected_project: usize,
    selected_task: usize,
    mode: InputMode,
    message: String,
}

impl UiState {
    fn new() -> Self {
        Self {
            pane: Pane::Projects,
            selected_project: 0,
            selected_task: 0,
            mode: InputMode::Normal,
            message: "Create a project with n, or select a project".to_string(),
        }
    }
}

pub fn run(application: &mut Application) -> Result<(), Box<dyn Error>> {
    enable_raw_mode()?;
    if let Err(error) = execute!(io::stdout(), EnterAlternateScreen) {
        let _ = disable_raw_mode();
        return Err(error.into());
    }
    let mut terminal = match Terminal::new(CrosstermBackend::new(io::stdout())) {
        Ok(terminal) => terminal,
        Err(error) => {
            let _ = disable_raw_mode();
            let _ = execute!(io::stdout(), LeaveAlternateScreen);
            return Err(error.into());
        }
    };
    let result = run_loop(&mut terminal, application);
    let raw_mode_result = disable_raw_mode();
    let screen_result = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    let cursor_result = terminal.show_cursor();
    result?;
    raw_mode_result?;
    screen_result?;
    cursor_result?;
    Ok(())
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    application: &mut Application,
) -> Result<(), Box<dyn Error>> {
    let mut state = UiState::new();
    loop {
        let projects = application.list_projects()?;
        if projects.is_empty() {
            state.selected_project = 0;
        } else {
            state.selected_project = state.selected_project.min(projects.len() - 1);
        }
        let selected_project = projects.get(state.selected_project);
        let tasks = match selected_project {
            Some(project) => application.list_tasks(Some(project.id()))?,
            None => Vec::new(),
        };
        if tasks.is_empty() {
            state.selected_task = 0;
        } else {
            state.selected_task = state.selected_task.min(tasks.len() - 1);
        }

        let session = application.current_session()?;
        if session
            .as_ref()
            .is_some_and(|session| session.status() == SessionStatus::Completed)
        {
            notify_session_completion(application.settings()?, &TerminalBell)?;
            state.message = "Focus session completed".to_string();
        }
        terminal.draw(|frame| render(frame, &projects, &tasks, session.as_ref(), &state))?;

        if event::poll(Duration::from_millis(250))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && handle_key(key.code, &mut state, application, &projects, &tasks)?
        {
            break;
        }
    }
    Ok(())
}

fn handle_key(
    code: KeyCode,
    state: &mut UiState,
    application: &mut Application,
    projects: &[Project],
    tasks: &[Task],
) -> Result<bool, Box<dyn Error>> {
    let mode = std::mem::replace(&mut state.mode, InputMode::Normal);
    match mode {
        InputMode::Normal => handle_normal_key(code, state, application, projects, tasks),
        mode => handle_modal_key(code, mode, state, application, projects),
    }
}

fn handle_normal_key(
    code: KeyCode,
    state: &mut UiState,
    application: &mut Application,
    projects: &[Project],
    tasks: &[Task],
) -> Result<bool, Box<dyn Error>> {
    match code {
        KeyCode::Char('q') | KeyCode::Esc => return Ok(true),
        KeyCode::Tab => {
            state.pane = match state.pane {
                Pane::Projects => Pane::Tasks,
                Pane::Tasks => Pane::Projects,
            };
        }
        KeyCode::Char('t') => {
            state.mode = timer_settings_mode(application.settings()?);
        }
        KeyCode::Up if state.pane == Pane::Projects && !projects.is_empty() => {
            state.selected_project = state.selected_project.saturating_sub(1);
            state.selected_task = 0;
        }
        KeyCode::Down if state.pane == Pane::Projects && !projects.is_empty() => {
            state.selected_project = (state.selected_project + 1).min(projects.len() - 1);
            state.selected_task = 0;
        }
        KeyCode::Up if state.pane == Pane::Tasks && !tasks.is_empty() => {
            state.selected_task = state.selected_task.saturating_sub(1);
        }
        KeyCode::Down if state.pane == Pane::Tasks && !tasks.is_empty() => {
            state.selected_task = (state.selected_task + 1).min(tasks.len() - 1);
        }
        KeyCode::Char('n') if state.pane == Pane::Projects => {
            state.mode = InputMode::ProjectName(String::new());
        }
        KeyCode::Char('n') if state.pane == Pane::Tasks => {
            if projects.is_empty() {
                state.message = "Create or select a project before adding a task".to_string();
            } else {
                state.mode = InputMode::TaskTitle(String::new());
            }
        }
        KeyCode::Enter if state.pane == Pane::Projects && !projects.is_empty() => {
            state.pane = Pane::Tasks;
            state.selected_task = 0;
        }
        KeyCode::Char('x') if state.pane == Pane::Projects && !projects.is_empty() => {
            let project = &projects[state.selected_project];
            if project.is_archived() {
                state.message = "This project is already archived".to_string();
            } else {
                state.mode = InputMode::ConfirmArchive {
                    project_id: project.id(),
                    project_name: project.name().to_string(),
                };
            }
        }
        KeyCode::Char('r') if state.pane == Pane::Projects && !projects.is_empty() => {
            let project = &projects[state.selected_project];
            let priority = match project.priority() {
                ProjectPriority::Critical => ProjectPriority::High,
                ProjectPriority::High => ProjectPriority::Medium,
                ProjectPriority::Medium => ProjectPriority::Low,
                ProjectPriority::Low => ProjectPriority::Critical,
            };
            match application.set_project_priority(project.id(), priority) {
                Ok(()) => state.message = format!("Priority changed to {priority:?}"),
                Err(error) => state.message = expected_ui_error(error)?,
            }
        }
        KeyCode::Char(' ') if state.pane == Pane::Tasks && !tasks.is_empty() => {
            let task = &tasks[state.selected_task];
            let result = if task.is_completed() {
                application.reopen_task(task.id())
            } else {
                application.complete_task(task.id())
            };
            match result {
                Ok(()) => {
                    state.message = if task.is_completed() {
                        format!("Reopened: {}", task.title())
                    } else {
                        format!("Completed: {}", task.title())
                    };
                }
                Err(error) => state.message = expected_ui_error(error)?,
            }
        }
        KeyCode::Char('s') if state.pane == Pane::Tasks && !tasks.is_empty() => {
            let task = &tasks[state.selected_task];
            match application.start_focus_session(task.id()) {
                Ok(_) => state.message = format!("Started focus session: {}", task.title()),
                Err(error) => state.message = expected_ui_error(error)?,
            }
        }
        KeyCode::Char('b') => match application.start_next_break_session() {
            Ok(_) => state.message = "Started next break".to_string(),
            Err(error) => state.message = expected_ui_error(error)?,
        },
        KeyCode::Char('p') => match application.current_session()? {
            Some(session) if session.status() == SessionStatus::Running => {
                match application.pause_session() {
                    Ok(()) => state.message = "Paused session".to_string(),
                    Err(error) => state.message = expected_ui_error(error)?,
                }
            }
            Some(session) if session.status() == SessionStatus::Paused => {
                match application.resume_session() {
                    Ok(()) => state.message = "Resumed session".to_string(),
                    Err(error) => state.message = expected_ui_error(error)?,
                }
            }
            _ => state.message = "No running or paused session".to_string(),
        },
        KeyCode::Char('c') => match application.cancel_session() {
            Ok(()) => state.message = "Cancelled session".to_string(),
            Err(error) => state.message = expected_ui_error(error)?,
        },
        _ => {}
    }
    Ok(false)
}

fn handle_modal_key(
    code: KeyCode,
    mode: InputMode,
    state: &mut UiState,
    application: &mut Application,
    projects: &[Project],
) -> Result<bool, Box<dyn Error>> {
    match mode {
        InputMode::ProjectName(mut name) => match code {
            KeyCode::Esc => state.message = "Project creation cancelled".to_string(),
            KeyCode::Enter if name.trim().is_empty() => {
                state.message = "Project name cannot be empty".to_string();
                state.mode = InputMode::ProjectName(name);
            }
            KeyCode::Enter => match application.create_project(&name) {
                Ok((id, _)) => {
                    let updated_projects = application.list_projects()?;
                    state.selected_project = updated_projects
                        .iter()
                        .position(|project| project.id() == id)
                        .unwrap_or(0);
                    state.pane = Pane::Projects;
                    state.message = "Project created".to_string();
                }
                Err(error) => {
                    state.message = expected_ui_error(error)?;
                    state.mode = InputMode::ProjectName(name);
                }
            },
            KeyCode::Char(character) => {
                name.push(character);
                state.mode = InputMode::ProjectName(name);
            }
            KeyCode::Backspace => {
                name.pop();
                state.mode = InputMode::ProjectName(name);
            }
            _ => state.mode = InputMode::ProjectName(name),
        },
        InputMode::TaskTitle(mut title) => match code {
            KeyCode::Esc => state.message = "Task creation cancelled".to_string(),
            KeyCode::Enter if title.trim().is_empty() => {
                state.message = "Task title cannot be empty".to_string();
                state.mode = InputMode::TaskTitle(title);
            }
            KeyCode::Enter => {
                let Some(project) = projects.get(state.selected_project) else {
                    state.message = "Select a project before adding a task".to_string();
                    return Ok(false);
                };
                let categories = application.list_categories_for_project(project.id())?;
                if categories.is_empty() {
                    match application.create_category(project.id(), "Tasks") {
                        Ok(category_id) => match application.create_task(category_id, &title, None)
                        {
                            Ok(_) => {
                                state.selected_task = usize::MAX;
                                state.message =
                                    "Task created in the default Tasks category".to_string();
                            }
                            Err(error) => {
                                state.message = expected_ui_error(error)?;
                            }
                        },
                        Err(error) => {
                            state.message = expected_ui_error(error)?;
                        }
                    }
                } else {
                    state.mode = InputMode::TaskCategory {
                        title,
                        categories,
                        selected: 0,
                    };
                }
            }
            KeyCode::Char(character) => {
                title.push(character);
                state.mode = InputMode::TaskTitle(title);
            }
            KeyCode::Backspace => {
                title.pop();
                state.mode = InputMode::TaskTitle(title);
            }
            _ => state.mode = InputMode::TaskTitle(title),
        },
        InputMode::TaskCategory {
            title,
            categories,
            mut selected,
        } => match code {
            KeyCode::Esc => state.message = "Task creation cancelled".to_string(),
            KeyCode::Up => {
                selected = selected.saturating_sub(1);
                state.mode = InputMode::TaskCategory {
                    title,
                    categories,
                    selected,
                };
            }
            KeyCode::Down => {
                selected = (selected + 1).min(categories.len().saturating_sub(1));
                state.mode = InputMode::TaskCategory {
                    title,
                    categories,
                    selected,
                };
            }
            KeyCode::Enter => {
                if let Some(category) = categories.get(selected) {
                    match application.create_task(category.id(), &title, None) {
                        Ok(_) => {
                            state.selected_task = usize::MAX;
                            state.message = format!("Task added to {}", category.name());
                        }
                        Err(error) => {
                            state.message = expected_ui_error(error)?;
                            state.mode = InputMode::TaskCategory {
                                title,
                                categories,
                                selected,
                            };
                        }
                    }
                }
            }
            _ => {
                state.mode = InputMode::TaskCategory {
                    title,
                    categories,
                    selected,
                };
            }
        },
        InputMode::ConfirmArchive {
            project_id,
            project_name,
        } => match code {
            KeyCode::Esc => state.message = "Project archival cancelled".to_string(),
            KeyCode::Enter => match application.archive_project(project_id) {
                Ok(()) => state.message = format!("Archived project: {project_name}"),
                Err(error) => state.message = expected_ui_error(error)?,
            },
            _ => {
                state.mode = InputMode::ConfirmArchive {
                    project_id,
                    project_name,
                };
            }
        },
        InputMode::TimerSettings {
            mut focus_minutes,
            mut short_break_minutes,
            mut long_break_minutes,
            mut sessions_until_long_break,
            mut sound_enabled,
            mut selected,
            mut editing,
        } => match code {
            KeyCode::Esc => state.message = "Timer settings cancelled".to_string(),
            KeyCode::Up => {
                selected = selected.saturating_sub(1);
                editing = false;
                state.mode = InputMode::TimerSettings {
                    focus_minutes,
                    short_break_minutes,
                    long_break_minutes,
                    sessions_until_long_break,
                    sound_enabled,
                    selected,
                    editing,
                };
            }
            KeyCode::Down => {
                selected = (selected + 1).min(4);
                editing = false;
                state.mode = InputMode::TimerSettings {
                    focus_minutes,
                    short_break_minutes,
                    long_break_minutes,
                    sessions_until_long_break,
                    sound_enabled,
                    selected,
                    editing,
                };
            }
            KeyCode::Char(' ') if selected == 4 => {
                sound_enabled = !sound_enabled;
                state.mode = InputMode::TimerSettings {
                    focus_minutes,
                    short_break_minutes,
                    long_break_minutes,
                    sessions_until_long_break,
                    sound_enabled,
                    selected,
                    editing: false,
                };
            }
            KeyCode::Char(character) if selected < 4 && character.is_ascii_digit() => {
                let value = match selected {
                    0 => &mut focus_minutes,
                    1 => &mut short_break_minutes,
                    2 => &mut long_break_minutes,
                    _ => &mut sessions_until_long_break,
                };
                if !editing {
                    value.clear();
                }
                value.push(character);
                state.mode = InputMode::TimerSettings {
                    focus_minutes,
                    short_break_minutes,
                    long_break_minutes,
                    sessions_until_long_break,
                    sound_enabled,
                    selected,
                    editing: true,
                };
            }
            KeyCode::Char(_) if selected < 4 => {
                state.message = "Timer values must contain digits only".to_string();
                state.mode = InputMode::TimerSettings {
                    focus_minutes,
                    short_break_minutes,
                    long_break_minutes,
                    sessions_until_long_break,
                    sound_enabled,
                    selected,
                    editing,
                };
            }
            KeyCode::Backspace if selected < 4 => {
                let value = match selected {
                    0 => &mut focus_minutes,
                    1 => &mut short_break_minutes,
                    2 => &mut long_break_minutes,
                    _ => &mut sessions_until_long_break,
                };
                if !editing {
                    value.clear();
                } else {
                    value.pop();
                }
                state.mode = InputMode::TimerSettings {
                    focus_minutes,
                    short_break_minutes,
                    long_break_minutes,
                    sessions_until_long_break,
                    sound_enabled,
                    selected,
                    editing: true,
                };
            }
            KeyCode::Enter => {
                let values = (|| {
                    Some((
                        focus_minutes.parse::<u32>().ok()?,
                        short_break_minutes.parse::<u32>().ok()?,
                        long_break_minutes.parse::<u32>().ok()?,
                        sessions_until_long_break.parse::<u32>().ok()?,
                    ))
                })();
                let Some((focus, short, long, interval)) = values else {
                    state.message = "Enter a positive number for each timer value".to_string();
                    state.mode = InputMode::TimerSettings {
                        focus_minutes,
                        short_break_minutes,
                        long_break_minutes,
                        sessions_until_long_break,
                        sound_enabled,
                        selected,
                        editing,
                    };
                    return Ok(false);
                };
                match Settings::new(focus, short, long, interval, sound_enabled) {
                    Ok(settings) => {
                        application.save_settings(&settings)?;
                        state.message = "Timer settings saved".to_string();
                    }
                    Err(error) => {
                        state.message = error.to_string();
                        state.mode = InputMode::TimerSettings {
                            focus_minutes,
                            short_break_minutes,
                            long_break_minutes,
                            sessions_until_long_break,
                            sound_enabled,
                            selected,
                            editing,
                        };
                    }
                }
            }
            _ => {
                state.mode = InputMode::TimerSettings {
                    focus_minutes,
                    short_break_minutes,
                    long_break_minutes,
                    sessions_until_long_break,
                    sound_enabled,
                    selected,
                    editing,
                };
            }
        },
        InputMode::Normal => {}
    }
    Ok(false)
}

fn expected_ui_error(error: ApplicationError) -> Result<String, Box<dyn Error>> {
    let expected = matches!(
        &error,
        ApplicationError::Project(
            ProjectServiceError::InvalidName
                | ProjectServiceError::DuplicateName
                | ProjectServiceError::ProjectNotFound
                | ProjectServiceError::AlreadyArchived
        ) | ApplicationError::Category(
            CategoryServiceError::ProjectNotFound
                | CategoryServiceError::ProjectArchived
                | CategoryServiceError::CategoryNotFound
                | CategoryServiceError::DuplicateName
                | CategoryServiceError::Category(_)
        ) | ApplicationError::Task(
            TaskServiceError::CategoryNotFound
                | TaskServiceError::ProjectNotFound
                | TaskServiceError::ProjectArchived
                | TaskServiceError::TaskNotFound
                | TaskServiceError::Task(_)
        ) | ApplicationError::FocusSession(
            FocusSessionServiceError::ActiveSessionExists
                | FocusSessionServiceError::ActiveSessionNotFound
                | FocusSessionServiceError::TaskNotFound
                | FocusSessionServiceError::CategoryNotFound
                | FocusSessionServiceError::ProjectNotFound
                | FocusSessionServiceError::ProjectArchived
                | FocusSessionServiceError::DurationTooLarge
                | FocusSessionServiceError::InvalidDuration
                | FocusSessionServiceError::InvalidInterval
                | FocusSessionServiceError::InvalidSessionKind
                | FocusSessionServiceError::InvalidTransition
        )
    );
    if expected {
        Ok(error.to_string())
    } else {
        Err(error.into())
    }
}

fn render(
    frame: &mut ratatui::Frame<'_>,
    projects: &[Project],
    tasks: &[Task],
    session: Option<&FocusSession>,
    state: &UiState,
) {
    let has_selected_project = projects.get(state.selected_project).is_some();
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(6),
            Constraint::Length(3),
            Constraint::Length(2),
        ])
        .split(frame.area());

    frame.render_widget(
        Paragraph::new("FOCUS — projects, tasks, and focus sessions")
            .style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )
            .block(Block::default().borders(Borders::ALL)),
        areas[0],
    );

    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(35), Constraint::Percentage(65)])
        .split(areas[1]);
    let project_items = if projects.is_empty() {
        vec![ListItem::new("No projects yet — press n to create one")]
    } else {
        projects
            .iter()
            .map(|project| {
                let status = if project.is_archived() {
                    "archived"
                } else {
                    "active"
                };
                ListItem::new(format!(
                    "{}  [{:?}, {status}]",
                    project.name(),
                    project.priority()
                ))
            })
            .collect()
    };
    let projects_list = List::new(project_items)
        .block(
            Block::default()
                .title("Projects")
                .borders(Borders::ALL)
                .border_style(pane_border_style(state.pane == Pane::Projects)),
        )
        .highlight_style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");
    let mut project_list_state = ListState::default();
    if !projects.is_empty() {
        project_list_state.select(Some(state.selected_project));
    }
    frame.render_stateful_widget(projects_list, panes[0], &mut project_list_state);

    let task_items = if !has_selected_project {
        vec![ListItem::new("Select a project to view its tasks")]
    } else if tasks.is_empty() {
        vec![ListItem::new("No tasks yet — press n to create one")]
    } else {
        tasks
            .iter()
            .map(|task| {
                let status = if task.is_completed() { "[x]" } else { "[ ]" };
                ListItem::new(format!(
                    "{status} {}  {}",
                    task.title(),
                    task.description().unwrap_or("")
                ))
            })
            .collect()
    };
    let tasks_list = List::new(task_items)
        .block(
            Block::default()
                .title("Tasks")
                .borders(Borders::ALL)
                .border_style(pane_border_style(state.pane == Pane::Tasks)),
        )
        .highlight_style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");
    let mut task_list_state = ListState::default();
    if !tasks.is_empty() && has_selected_project {
        task_list_state.select(Some(state.selected_task));
    }
    frame.render_stateful_widget(tasks_list, panes[1], &mut task_list_state);

    let timer = session
        .map(|session| {
            let remaining = session.remaining_seconds(chrono::Utc::now());
            format!(
                "{:?} {:?}  {:02}:{:02}",
                session.kind(),
                session.status(),
                remaining / 60,
                remaining % 60
            )
        })
        .unwrap_or_else(|| "No active session".to_string());
    frame.render_widget(
        Paragraph::new(timer).block(Block::default().title("Timer").borders(Borders::ALL)),
        areas[2],
    );

    frame.render_widget(
        Paragraph::new(format!(
            "{}  |  Tab pane  ↑/↓ select  n new  t timer settings  Enter open  x archive  r priority  Space complete  s focus  b break  p pause/resume  c cancel  q quit",
            state.message
        ))
        .wrap(Wrap { trim: true }),
        areas[3],
    );

    render_modal(frame, &state.mode);
}

fn pane_border_style(active: bool) -> Style {
    if active {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    }
}

fn timer_settings_mode(settings: Settings) -> InputMode {
    InputMode::TimerSettings {
        focus_minutes: settings.focus_minutes().to_string(),
        short_break_minutes: settings.short_break_minutes().to_string(),
        long_break_minutes: settings.long_break_minutes().to_string(),
        sessions_until_long_break: settings.sessions_until_long_break().to_string(),
        sound_enabled: settings.sound_enabled(),
        selected: 0,
        editing: false,
    }
}

fn render_modal(frame: &mut ratatui::Frame<'_>, mode: &InputMode) {
    if matches!(mode, InputMode::Normal) {
        return;
    }
    let area = centered_rect(60, 60, frame.area());
    frame.render_widget(Clear, area);
    match mode {
        InputMode::ProjectName(name) => {
            frame.render_widget(
                Paragraph::new(format!("Project name: {name}_\n\nEnter save   Esc cancel"))
                    .block(Block::default().title("New project").borders(Borders::ALL)),
                area,
            );
        }
        InputMode::TaskTitle(title) => {
            frame.render_widget(
                Paragraph::new(format!(
                    "Task title: {title}_\n\nEnter continue   Esc cancel"
                ))
                .block(Block::default().title("New task").borders(Borders::ALL)),
                area,
            );
        }
        InputMode::TaskCategory {
            title,
            categories,
            selected,
        } => {
            let inner = centered_rect(80, 80, area);
            let items = categories
                .iter()
                .map(|category| ListItem::new(category.name()))
                .collect::<Vec<_>>();
            let mut list_state = ListState::default();
            if !categories.is_empty() {
                list_state.select(Some(*selected));
            }
            frame.render_widget(
                Block::default()
                    .title(format!("Choose a category for: {title}"))
                    .borders(Borders::ALL),
                area,
            );
            frame.render_stateful_widget(
                List::new(items).highlight_symbol("> ").highlight_style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                inner,
                &mut list_state,
            );
        }
        InputMode::ConfirmArchive { project_name, .. } => {
            frame.render_widget(
                Paragraph::new(format!(
                    "Archive project '{project_name}'?\n\nEnter confirm   Esc cancel"
                ))
                .block(Block::default().title("Confirm").borders(Borders::ALL))
                .wrap(Wrap { trim: true }),
                area,
            );
        }
        InputMode::TimerSettings {
            focus_minutes,
            short_break_minutes,
            long_break_minutes,
            sessions_until_long_break,
            sound_enabled,
            selected,
            ..
        } => {
            let fields = [
                ("Focus minutes", focus_minutes.as_str()),
                ("Short break minutes", short_break_minutes.as_str()),
                ("Long break minutes", long_break_minutes.as_str()),
                (
                    "Sessions until long break",
                    sessions_until_long_break.as_str(),
                ),
            ];
            let mut lines = fields
                .iter()
                .enumerate()
                .map(|(index, (label, value))| {
                    let marker = if index == *selected { ">" } else { " " };
                    format!("{marker} {label}: {value}")
                })
                .collect::<Vec<_>>();
            let sound_marker = if *selected == 4 { ">" } else { " " };
            lines.push(format!(
                "{sound_marker} Sound notification: {} (Space toggles)",
                if *sound_enabled { "on" } else { "off" }
            ));
            lines.push(String::new());
            lines.push("Up/Down choose  Digits edit  Backspace clear".to_string());
            lines.push("Enter save  Esc cancel".to_string());
            frame.render_widget(
                Paragraph::new(lines.join("\n"))
                    .block(
                        Block::default()
                            .title("Timer settings")
                            .borders(Borders::ALL),
                    )
                    .wrap(Wrap { trim: true }),
                area,
            );
        }
        InputMode::Normal => {}
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}

#[cfg(test)]
mod tests;
