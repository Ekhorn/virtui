use ratatui::{
    DefaultTerminal,
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    layout::{Constraint, Layout},
    style::{Color, Style, Stylize},
    text::Line,
    widgets::{Block, List, ListItem, ListState, Paragraph},
};
use std::{error::Error, io, process::Command};

enum Action {
    Select,
}

struct VM {
    name: String,
    is_running: bool,
}

struct App {
    vms: Vec<VM>,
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

    fn fetch_vms() -> Vec<VM> {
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

                        vms.push(VM {
                            name,
                            is_running: state.to_lowercase() == "running",
                        });
                    }
                }
            }
            _ => {
                // If the command fails (e.g. permission denied),
                // we return an empty list or a "Permission Denied" mock item
                vms.push(VM {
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
    let mut terminal = ratatui::init();

    let mut app = App::new();
    let app_result = run_app(&mut terminal, &mut app);

    ratatui::restore();

    if let Err(err) = app_result {
        eprintln!("{:?}", err)
    }

    Ok(())
}

fn run_app(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    loop {
        terminal.draw(|f| ui(f, app))?;

        let mut action = None;
        while event::poll(std::time::Duration::from_millis(0))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                        KeyCode::Down | KeyCode::Char('j') => app.next(),
                        KeyCode::Up | KeyCode::Char('k') => app.previous(),
                        KeyCode::Enter | KeyCode::Char(' ') => action = Some(Action::Select),
                        _ => {}
                    }
                }
            }
        }

        if let Some(act) = action {
            match act {
                Action::Select => app.toggle_selected(),
            }
        }
    }
}

fn ui(f: &mut ratatui::Frame, app: &mut App) {
    // Split the screen into two chunks: the main list and a bottom instructions bar
    let [main_area, instructions_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(3)]).areas(f.area());

    // Build the list items based on the VM state
    let items = app.vms.iter().map(|vm| {
        let (status_text, status_color) = if vm.is_running {
            ("  [✓] Running", Color::Green)
        } else {
            ("  [ ] Stopped", Color::Red)
        };

        // OPTIMIZATION 3: The `Stylize` trait
        let line = Line::from(vec![
            format!("{:<20}", vm.name).into(),
            status_text.fg(status_color).bold(),
        ]);

        ListItem::new(line)
    });

    // Create the Stateful List
    let vms_list = List::new(items)
        .block(Block::bordered().title(" virt-tui "))
        .highlight_style(Style::new().bg(Color::DarkGray).bold())
        .highlight_symbol(">> ");

    // Render the list using our state object so it knows what is selected
    f.render_stateful_widget(vms_list, main_area, &mut app.state);

    // Build and render the instructions
    let instructions = Paragraph::new(Line::from(vec![
        " Navigate: ".into(),
        "↑/↓ or j/k".yellow(),
        "  |  Toggle Power: ".into(),
        "Space/Enter".yellow(),
        "  |  Quit: ".into(),
        "q/Esc".yellow(),
    ]))
    .block(Block::bordered());

    f.render_widget(instructions, instructions_area);
}
