mod app;
mod search;
mod ui;

use std::{
    io::{self, Stdout},
    sync::Arc,
    time::Duration,
};

use anyhow::Result;
use app::{App, Focus, SearchResult};
use arboard::Clipboard;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use search::{SearchProvider, nixpkgs::NixpkgsProvider};
use tokio::sync::mpsc;

type Tui = Terminal<CrosstermBackend<Stdout>>;

fn restore_terminal(terminal: &mut Tui) -> Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen,)?;
    terminal.show_cursor()?;
    Ok(())
}

fn copy_selected_package(app: &mut App) {
    let Some(name) = app.selected().map(|package| package.name.clone()) else {
        app.status = "No package selected".into();
        return;
    };

    match Clipboard::new().and_then(|mut clipboard| clipboard.set_text(&name)) {
        Ok(()) => app.status = format!("Copied {name} to clipboard"),
        Err(error) => app.status = format!("Clipboard failed: {error}"),
    }
}

async fn run(
    terminal: &mut Tui,
    app: &mut App,
    provider: Arc<dyn SearchProvider>,
    tx: mpsc::UnboundedSender<SearchResult>,
    mut rx: mpsc::UnboundedReceiver<SearchResult>,
) -> Result<()> {
    loop {
        // Receive completed asynchronous searches.
        while let Ok(message) = rx.try_recv() {
            app.receive(message);
        }

        // Render without waiting for HTTP.
        terminal.draw(|frame| ui::render(frame, app))?;

        if app.should_quit {
            break;
        }

        // Event polling is bounded. HTTP requests execute in
        // Tokio tasks and never block this loop.
        if event::poll(Duration::from_millis(30))?
            && let Event::Key(key) = event::read()?
        {
            if key.kind != KeyEventKind::Press {
                continue;
            }

            match key.code {
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    app.should_quit = true;
                }

                KeyCode::Esc => {
                    app.should_quit = true;
                }

                KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    app.previous();
                }

                KeyCode::Char('n') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    app.next();
                }

                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    app.clear_focused();
                }

                KeyCode::Char('y') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    copy_selected_package(app);
                }

                KeyCode::Tab | KeyCode::BackTab => {
                    app.toggle_focus();
                }

                KeyCode::Char('q') if app.focus == Focus::Query && app.query.is_empty() => {
                    app.should_quit = true;
                }

                KeyCode::Enter => {
                    app.search(provider.clone(), tx.clone());
                }

                KeyCode::Left => {
                    if app.change_channel(-1) {
                        app.search(provider.clone(), tx.clone());
                    }
                }

                KeyCode::Right => {
                    if app.change_channel(1) {
                        app.search(provider.clone(), tx.clone());
                    }
                }

                KeyCode::Up => app.previous(),
                KeyCode::Down => app.next(),

                KeyCode::Backspace => {
                    app.pop_char();
                }

                KeyCode::Char(character)
                    if !key.modifiers.contains(KeyModifiers::CONTROL)
                        && !key.modifiers.contains(KeyModifiers::ALT) =>
                {
                    app.push_char(character);
                }

                _ => {}
            }
        }
    }

    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let nixpkgs = NixpkgsProvider::load().await?;
    let mut app = App::default();
    app.channels = nixpkgs.channels();
    if let Some(channel) = app.channels.first() {
        app.channel_input = channel.clone();
    }

    let provider: Arc<dyn SearchProvider> = Arc::new(nixpkgs);

    let (tx, rx) = mpsc::unbounded_channel();

    if let Some(query) = std::env::args().nth(1) {
        app.query = query;
        app.search(provider.clone(), tx.clone());
    }

    enable_raw_mode()?;

    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run(&mut terminal, &mut app, provider.clone(), tx, rx).await;

    let restore_result = restore_terminal(&mut terminal);

    result?;
    restore_result?;

    Ok(())
}
