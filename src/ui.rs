use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
};

use crate::app::{App, Focus};

pub fn render(frame: &mut Frame, app: &App) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(5),
        ])
        .split(frame.area());

    let header = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(rows[0]);

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(rows[1]);

    render_query(frame, app, header[0]);
    render_channel(frame, app, header[1]);
    render_packages(frame, app, columns[0]);
    render_details(frame, app, columns[1]);
    render_keymap(frame, app, rows[2]);
}

fn render_query(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let title = if app.loading {
        " Package · searching "
    } else {
        " Package "
    };

    let block = input_block(title, app.focus == Focus::Query);
    let text_area = block.inner(area);

    frame.render_widget(
        Paragraph::new(app.query.as_str())
            .style(Style::default().fg(Color::White))
            .block(block),
        area,
    );

    if app.focus == Focus::Query {
        place_cursor(frame, text_area, app.query.chars().count());
    }
}

fn render_channel(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let focused = app.focus == Focus::Channel;
    let block = input_block(" Channel ", focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let current = app.channel_input.trim();
    let left_width = (app.channel_input.chars().count() as u16)
        .saturating_add(1)
        .min(inner.width);
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_width), Constraint::Min(0)])
        .split(inner);

    let current_style = if focused {
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    };

    frame.render_widget(
        Paragraph::new(app.channel_input.as_str()).style(current_style),
        columns[0],
    );

    let presets = app
        .channels
        .iter()
        .map(|channel| {
            let style = if channel == current {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            Span::styled(format!("{channel}  "), style)
        })
        .collect::<Vec<_>>();

    frame.render_widget(
        Paragraph::new(Line::from(presets)).alignment(Alignment::Right),
        columns[1],
    );

    if focused {
        place_cursor(frame, columns[0], app.channel_input.chars().count());
    }
}

fn render_packages(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let items = app
        .results
        .iter()
        .map(|package| {
            let title = Line::from(vec![
                Span::styled(
                    package.name.clone(),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  {}", package.version),
                    Style::default().fg(Color::Yellow),
                ),
            ]);

            let description = Line::from(Span::styled(
                package.description.clone(),
                Style::default().fg(Color::Gray),
            ));

            ListItem::new(vec![title, description])
        })
        .collect::<Vec<_>>();

    let mut list_state = ListState::default();

    if !app.results.is_empty() {
        list_state.select(Some(app.selected));
    }

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!(" Packages ({}) ", app.results.len())),
        )
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");

    frame.render_stateful_widget(list, area, &mut list_state);
}

fn render_details(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let detail = if let Some(package) = app.selected() {
        let mut lines = vec![
            Line::from(Span::styled(
                package.name.as_str(),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(format!("Version: {}", package.version)),
            Line::from(""),
            Line::from(Span::styled(
                "Description",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Line::from(package.description.as_str()),
        ];

        if !package.long_description.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "Long description",
                Style::default().add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(package.long_description.as_str()));
        }

        if !package.license.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "License",
                Style::default().add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(package.license.as_str()));
        }

        if !package.homepage.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "Homepage",
                Style::default().add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(package.homepage.as_str()));
        }

        if !package.programs.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "Programs",
                Style::default().add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(package.programs.join(", ")));
        }

        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "Install",
            Style::default().add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(format!(
            "nix profile install nixpkgs#{}",
            package.name
        )));

        lines
    } else {
        vec![
            Line::from("No package selected"),
            Line::from(""),
            Line::from("Search for a package to inspect it."),
        ]
    };

    frame.render_widget(
        Paragraph::new(detail).wrap(Wrap { trim: true }).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Details ")
                .padding(ratatui::widgets::Padding::uniform(1)),
        ),
        area,
    );
}

fn render_keymap(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let lines = vec![
        Line::from(Span::styled(
            app.status.as_str(),
            Style::default().fg(Color::Green),
        )),
        Line::from("Tab switch field    Enter search    ←/→ channel version"),
        Line::from("Ctrl-p/n ↑/↓ list   Ctrl-y copy name   Ctrl-u clear   Esc quit"),
    ];

    frame.render_widget(
        Paragraph::new(lines).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Keys ")
                .border_style(Style::default().fg(Color::DarkGray)),
        ),
        area,
    );
}

fn input_block(title: &str, focused: bool) -> Block<'_> {
    let border = if focused { Color::Yellow } else { Color::Cyan };
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border))
        .title(Line::from(Span::styled(
            title,
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )))
}

fn place_cursor(frame: &mut Frame, area: ratatui::layout::Rect, chars: usize) {
    let x = area.x.saturating_add(chars as u16);
    let max_x = area.x.saturating_add(area.width.saturating_sub(1));
    frame.set_cursor_position((x.min(max_x), area.y));
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend, style::Color};

    use crate::app::App;

    use super::*;

    #[test]
    fn channel_title_is_visible_and_presets_sit_on_the_right() {
        let mut app = App::default();
        app.channel_input = "unstable".into();
        app.channels = vec!["unstable".into(), "26.05".into(), "25.11".into()];

        let backend = TestBackend::new(100, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| render(frame, &app)).unwrap();
        let buffer = terminal.backend().buffer().clone();

        let mut title = None;
        let mut names = Vec::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                let cell = &buffer[(x, y)];
                if cell.symbol() == "C" && title.is_none() {
                    let word: String = (0..7)
                        .map(|offset| buffer[(x + offset, y)].symbol())
                        .collect();
                    if word == "Channel" {
                        title = Some(cell.style().fg);
                    }
                }
            }
        }

        let row = 1;
        let mut token = String::new();
        let mut token_x = 0;
        for x in 0..buffer.area.width {
            let symbol = buffer[(x, row)].symbol();
            if symbol == " " {
                if token == "unstable" || token == "26.05" || token == "25.11" {
                    names.push((token.clone(), token_x, buffer[(token_x, row)].style().fg));
                }
                token.clear();
            } else {
                if token.is_empty() {
                    token_x = x;
                }
                token.push_str(symbol);
            }
        }

        assert_eq!(title, Some(Some(Color::Yellow)));
        let current = names
            .iter()
            .find(|(name, _, _)| name == "unstable")
            .unwrap();
        let preset = names.iter().rfind(|(name, _, _)| name == "25.11").unwrap();
        assert!(current.1 < preset.1);
        assert_ne!(preset.2, Some(Color::Black));
        assert_ne!(current.2, Some(Color::Black));
    }
}
