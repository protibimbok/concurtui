//! Every command's output in one log, each line labelled with its command.

mod splitter;

use std::collections::VecDeque;
use std::rc::Rc;

use crossterm::style::SetForegroundColor;
use ratatui::backend::IntoCrossterm;
use ratatui::style::Color;
use ratatui::text::Span;

use crate::prefix::{Fields, Prefix};
use crate::size::PaneSize;
use crate::timestamp::Timestamp;
use crate::view::{SCROLLBACK, View};
use splitter::Splitter;

const RESET: &[u8] = b"\x1b[m";

pub struct Stream {
    view: View,
    prefix: Prefix,
    timestamp: Timestamp,
    sources: Vec<Source>,
    /// Oldest first. Kept so the view can be drawn again.
    lines: VecDeque<Line>,
    drawn: bool,
    /// Columns of the widest prefix so far; shorter ones are padded to it.
    width: usize,
    /// How many of the newest lines `take_plain` hasn't returned yet.
    fresh: usize,
}

/// What the lines of one command are labelled with.
pub struct Label {
    pub name: String,
    pub command: String,
    pub color: Color,
    pub pid: Option<u32>,
}

struct Source {
    label: Label,
    splitter: Splitter,
    hidden: bool,
}

struct Line {
    source: usize,
    prefix: Rc<str>,
    text: Vec<u8>,
}

impl Stream {
    pub fn new(prefix: Prefix, timestamp: Timestamp, labels: Vec<Label>, size: PaneSize) -> Self {
        let sources = labels
            .into_iter()
            .map(|label| Source {
                label,
                splitter: Splitter::default(),
                hidden: false,
            })
            .collect();
        let mut stream = Self {
            view: View::new(size),
            prefix,
            timestamp,
            sources,
            lines: VecDeque::new(),
            drawn: false,
            width: 0,
            fresh: 0,
        };
        let widths = (0..stream.sources.len()).map(|i| Span::raw(stream.render(i)).width());
        stream.width = widths.max().unwrap_or(0);
        stream
    }

    /// A restarted command has a new pid.
    pub fn set_pid(&mut self, source: usize, pid: Option<u32>) {
        self.sources[source].label.pid = pid;
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn view_mut(&mut self) -> &mut View {
        &mut self.view
    }

    pub fn push(&mut self, source: usize, bytes: &[u8]) {
        let mut lines = Vec::new();
        self.sources[source]
            .splitter
            .feed(bytes, |text| lines.push(text));
        self.append(source, lines);
    }

    /// Ends the line command `source` was in the middle of, and adds `note`
    pub fn end(&mut self, source: usize, note: &str) {
        let mut lines: Vec<_> = self.sources[source].splitter.finish().into_iter().collect();
        lines.push(format!("\x1b[2m{note}").into_bytes());
        self.append(source, lines);
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.fresh = 0;
        self.redraw();
    }

    pub fn resize(&mut self, size: PaneSize) {
        if size == self.view.size() {
            return;
        }
        let at = self.view.screen().scrollback();
        self.view = View::new(size);
        self.redraw();
        self.view.scroll_to(at);
    }

    pub fn is_hidden(&self, source: usize) -> bool {
        self.sources[source].hidden
    }

    pub fn is_filtered(&self) -> bool {
        self.sources.iter().any(|source| source.hidden)
    }

    /// Hides or shows the lines of command `source`. The last command still
    /// shown can't be hidden.
    pub fn toggle(&mut self, source: usize) -> bool {
        let shown = self.sources.iter().filter(|s| !s.hidden).count();
        let Some(toggled) = self.sources.get_mut(source) else {
            return false;
        };
        if !toggled.hidden && shown == 1 {
            return false;
        }
        toggled.hidden = !toggled.hidden;
        self.redraw();
        true
    }

    pub fn formatted(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for line in &self.lines {
            if !self.sources[line.source].hidden {
                self.write(line, &mut bytes);
                bytes.push(b'\n');
            }
        }
        bytes
    }

    /// The lines added since the last call, as text without colors.
    pub fn take_plain(&mut self) -> Vec<u8> {
        let start = self.lines.len() - std::mem::take(&mut self.fresh);
        let mut bytes = Vec::new();
        for line in self.lines.range(start..) {
            if self.width > 0 {
                let prefix = &line.prefix;
                let pad = self.width - Span::raw(&**prefix).width();
                bytes.extend(format!("{prefix}{:pad$} │ ", "").into_bytes());
            }
            // The only escape sequences the splitter keeps set attributes.
            let mut escaped = false;
            for &byte in &line.text {
                if escaped {
                    escaped = byte != b'm';
                } else if byte == 0x1b {
                    escaped = true;
                } else {
                    bytes.push(byte);
                }
            }
            bytes.push(b'\n');
        }
        bytes
    }

    fn append(&mut self, source: usize, lines: Vec<Vec<u8>>) {
        if lines.is_empty() {
            return;
        }
        let prefix: Rc<str> = self.render(source).into();
        let width = Span::raw(&*prefix).width();
        if width > self.width {
            // The lines drawn so far are padded to the old width.
            self.width = width;
            let at = self.view.screen().scrollback();
            self.redraw();
            self.view.scroll_to(at);
        }
        self.fresh += lines.len();
        let mut bytes = Vec::new();
        for text in lines {
            let prefix = prefix.clone();
            let line = Line {
                source,
                prefix,
                text,
            };
            self.draw(&line, &mut bytes);
            self.lines.push_back(line);
        }
        let excess = self.lines.len().saturating_sub(SCROLLBACK);
        self.lines.drain(..excess);
        self.fresh = self.fresh.min(self.lines.len());
        self.view.process(&bytes);
    }

    fn render(&self, source: usize) -> String {
        let label = &self.sources[source].label;
        let time = if self.prefix.has_time() {
            self.timestamp.format(&chrono::Local::now().fixed_offset())
        } else {
            String::new()
        };
        self.prefix.render(&Fields {
            index: source,
            name: &label.name,
            command: &label.command,
            pid: label.pid,
            time: &time,
        })
    }

    fn redraw(&mut self) {
        self.view = View::new(self.view.size());
        self.drawn = false;
        let mut bytes = Vec::new();
        for line in std::mem::take(&mut self.lines) {
            self.draw(&line, &mut bytes);
            self.lines.push_back(line);
        }
        self.view.process(&bytes);
    }

    /// Writes `line` after what is drawn already, unless its command is hidden.
    fn draw(&mut self, line: &Line, bytes: &mut Vec<u8>) {
        if self.sources[line.source].hidden {
            return;
        }
        // The line break goes before the line, not after it, so the view
        // doesn't end in an empty row.
        if std::mem::replace(&mut self.drawn, true) {
            bytes.extend(b"\r\n");
        }
        self.write(line, bytes);
    }

    fn write(&self, line: &Line, bytes: &mut Vec<u8>) {
        if self.width > 0 {
            let color = SetForegroundColor(self.sources[line.source].label.color.into_crossterm());
            let prefix = &line.prefix;
            let pad = self.width - Span::raw(&**prefix).width();
            bytes.extend(format!("{color}{prefix}{:pad$}\x1b[m \x1b[2m│\x1b[m ", "").into_bytes());
        }
        bytes.extend(&line.text);
        bytes.extend(RESET);
    }
}

#[cfg(test)]
mod tests;
