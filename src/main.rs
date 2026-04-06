use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Terminal,
    backend::{Backend, CrosstermBackend},
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
};
use std::{error::Error, io, process::Command};

struct Vm {
    name: String,
    is_running: bool,
}

struct App {
    vms: Vec<Vm>,
    state: ListState,
}

const VIRSH_BASE: &[&str] = &["-c", "qemu:///system"];

impl App {
    fn new() -> App {
        let mut app = App {
            vms: App::fetch_vms(),
            state: ListState::default(),
        };
        if !app.vms.is_empty() {
            app.state.select(Some(0));
        }
        app
    }

    fn fetch_vms() -> Vec<Vm> {
        let mut vms = Vec::new();

        // Explicitly target the system URI so we see what virt-manager sees
        let output = Command::new("virsh")
            .args(VIRSH_BASE)
            .args(["list", "--all"])
            .output();

        match output {
            Ok(out) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                for line in stdout.lines().skip(2) {
                    let parts: Vec<&str> = line.split_whitespace().collect();

                    // Index 0: ID (or '-' for off)
                    // Index 1: Name
                    // Index 2+: State (shut off, running, paused)
                    if parts.len() >= 3 {
                        let name = parts[1].to_string();
                        let state = parts[2..].join(" ");

                        vms.push(Vm {
                            name,
                            is_running: state.to_lowercase() == "running",
                        });
                    }
                }
            }
            _ => {
                // If the command fails (e.g. permission denied),
                // we return an empty list or a "Permission Denied" mock item
                vms.push(Vm {
                    name: "Error: Run with sudo or check libvirt group".to_string(),
                    is_running: false,
                });
            }
        }
        vms
    }

    pub fn next(&mut self) {
        let i = match self.state.selected() {
            Some(i) => {
                if i >= self.vms.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.state.select(Some(i));
    }

    pub fn previous(&mut self) {
        let i = match self.state.selected() {
            Some(i) => {
                if i == 0 {
                    self.vms.len() - 1
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.state.select(Some(i));
    }

    pub fn toggle_selected(&mut self) {
        if let Some(i) = self.state.selected() {
            let vm = &mut self.vms[i];

            if vm.is_running {
                // Hard stop (equivalent to pulling the plug).
                // Use "shutdown" instead of "destroy" for a graceful ACPI shutdown.
                let _ = Command::new("virsh")
                    .args(VIRSH_BASE)
                    .args(["destroy", &vm.name])
                    .output();
            } else {
                let _ = Command::new("virsh")
                    .args(VIRSH_BASE)
                    .args(["start", &vm.name])
                    .output();
            }

            // Refresh the entire list to ensure we have the true system state
            self.vms = App::fetch_vms();
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new();
    let res = run_app(&mut terminal, &mut app);

    // Restore terminal state on exit
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("{:?}", err)
    }

    Ok(())
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> io::Result<()> {
    loop {
        terminal.draw(|f| ui(f, app))?;

        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                KeyCode::Down | KeyCode::Char('j') => app.next(),
                KeyCode::Up | KeyCode::Char('k') => app.previous(),
                KeyCode::Enter | KeyCode::Char(' ') => app.toggle_selected(),
                _ => {}
            }
        }
    }
}

fn ui(f: &mut ratatui::Frame, app: &mut App) {
    // Split the screen into two chunks: the main list and a bottom instructions bar
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(3)].as_ref())
        .split(f.size());

    // Build the list items based on the VM state
    let items: Vec<ListItem> = app
        .vms
        .iter()
        .map(|vm| {
            let (status_text, status_color) = if vm.is_running {
                ("  [✓] Running", Color::Green)
            } else {
                ("  [ ] Stopped", Color::Red)
            };

            let line = Line::from(vec![
                Span::styled(format!("{:<20}", vm.name), Style::default()),
                Span::styled(
                    status_text,
                    Style::default()
                        .fg(status_color)
                        .add_modifier(Modifier::BOLD),
                ),
            ]);
            ListItem::new(line)
        })
        .collect();

    // Create the Stateful List
    let vms_list = List::new(items)
        .block(Block::default().title(" virt-tui ").borders(Borders::ALL))
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol(">> ");

    // Render the list using our state object so it knows what is selected
    f.render_stateful_widget(vms_list, chunks[0], &mut app.state);

    // Build and render the instructions
    let instructions = Paragraph::new(Line::from(vec![
        Span::raw(" Navigate: "),
        Span::styled("↑/↓ or j/k", Style::default().fg(Color::Yellow)),
        Span::raw("  |  Toggle Power: "),
        Span::styled("Space/Enter", Style::default().fg(Color::Yellow)),
        Span::raw("  |  Quit: "),
        Span::styled("q/Esc", Style::default().fg(Color::Yellow)),
    ]))
    .block(Block::default().borders(Borders::ALL));

    f.render_widget(instructions, chunks[1]);
}
