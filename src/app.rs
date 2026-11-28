use std::sync::Arc;

use tokio::sync::mpsc;

use crate::search::{Package, SearchProvider};

pub struct SearchResult {
    pub id: u64,
    pub result: anyhow::Result<Vec<Package>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Query,
    Channel,
}

pub struct App {
    pub query: String,
    pub channel_input: String,
    pub channels: Vec<String>,
    pub focus: Focus,
    pub results: Vec<Package>,
    pub selected: usize,
    pub loading: bool,
    pub status: String,
    pub should_quit: bool,

    request_id: u64,
}

impl Default for App {
    fn default() -> Self {
        Self {
            query: String::new(),
            channel_input: "unstable".into(),
            channels: vec!["unstable".into(), "26.05".into(), "25.11".into()],
            focus: Focus::Query,
            results: Vec::new(),
            selected: 0,
            loading: false,
            status: "Ready".into(),
            should_quit: false,
            request_id: 0,
        }
    }
}

impl App {
    pub fn selected(&self) -> Option<&Package> {
        self.results.get(self.selected)
    }

    pub fn next(&mut self) {
        if self.selected + 1 < self.results.len() {
            self.selected += 1;
        }
    }

    pub fn previous(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    pub fn channel_name(&self) -> &str {
        let name = self.channel_input.trim();
        if name.is_empty() { "unstable" } else { name }
    }

    pub fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            Focus::Query => Focus::Channel,
            Focus::Channel => Focus::Query,
        };
    }

    pub fn push_char(&mut self, character: char) {
        self.focused_text().push(character);
    }

    pub fn pop_char(&mut self) {
        self.focused_text().pop();
    }

    pub fn clear_focused(&mut self) {
        self.focused_text().clear();
    }

    fn focused_text(&mut self) -> &mut String {
        match self.focus {
            Focus::Query => &mut self.query,
            Focus::Channel => &mut self.channel_input,
        }
    }

    /// Copy a known channel into the editable field. Returns whether a search
    /// should run again.
    pub fn change_channel(&mut self, delta: isize) -> bool {
        if self.channels.is_empty() {
            return false;
        }

        let current = self.channel_input.trim();
        let next = match self.channels.iter().position(|channel| channel == current) {
            Some(index) => {
                let len = self.channels.len() as isize;
                let next = (index as isize + delta).rem_euclid(len) as usize;
                self.channels[next].clone()
            }
            None if delta < 0 => self.channels[self.channels.len() - 1].clone(),
            None => self.channels[0].clone(),
        };

        if self.channel_input == next {
            return false;
        }

        self.channel_input = next;
        !self.query.trim().is_empty()
    }

    pub fn search<P>(&mut self, provider: Arc<P>, tx: mpsc::UnboundedSender<SearchResult>)
    where
        P: SearchProvider + ?Sized + 'static,
    {
        let query = self.query.trim().to_owned();
        let channel = self.channel_input.trim().to_owned();

        if query.is_empty() {
            self.status = "Enter a package name".into();
            return;
        }

        if channel.is_empty() {
            self.status = "Enter a channel".into();
            return;
        }

        self.request_id += 1;

        let id = self.request_id;

        self.loading = true;
        self.status = format!("Searching {channel}...");
        self.selected = 0;

        tokio::spawn(async move {
            let result = provider.search(&query, &channel).await;

            let _ = tx.send(SearchResult { id, result });
        });
    }

    pub fn receive(&mut self, message: SearchResult) {
        // Ignore stale responses.
        if message.id != self.request_id {
            return;
        }

        self.loading = false;

        match message.result {
            Ok(results) => {
                self.status = format!("{} packages found · {}", results.len(), self.channel_name());

                self.results = results;
                self.selected = 0;
            }

            Err(error) => {
                self.status = format!("Search failed: {error:#}");
                self.results.clear();
                self.selected = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_the_focused_field_and_cycles_channels() {
        let mut app = App::default();
        app.channels = vec!["unstable".into(), "26.05".into(), "25.11".into()];
        app.channel_input = "unstable".into();

        app.push_char('r');
        assert_eq!(app.query, "r");

        app.toggle_focus();
        app.push_char('x');
        assert_eq!(app.channel_input, "unstablex");
        assert!(app.change_channel(1));
        assert_eq!(app.channel_input, "unstable");

        app.query = "ripgrep".into();
        assert!(app.change_channel(1));
        assert_eq!(app.channel_input, "26.05");

        app.channel_input = "24.11".into();
        app.change_channel(-1);
        assert_eq!(app.channel_input, "25.11");
    }
}
