use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};

use crate::app::{App, Mode};

use super::{Areas, Theme};

/// Left side of the footer: the keys that do something right now, or the search.
/// The compact layout only points at the help instead of listing the keys.
pub(super) fn footer<'a>(app: &'a App, theme: &Theme, areas: &Areas) -> Vec<Span<'a>> {
    let compact = areas.compact;
    let search = app.search();
    let prompt = Style::new().fg(theme.warn).bold();
    match app.mode() {
        Mode::Search => {
            let mut spans = vec![
                Span::styled("/ ", prompt),
                Span::raw(search.query()),
                Span::styled("█", theme.warn),
            ];
            if search.is_active() {
                spans.push(match search.count() {
                    0 => Span::styled(" no matches", theme.error),
                    1 => Span::styled(" 1 match", theme.muted),
                    n => Span::styled(format!(" {n} matches"), theme.muted),
                });
            }
            spans
        }
        Mode::Input | Mode::InputLiteral => {
            hints(&[("esc", "normal mode"), ("^A esc", "send esc")], theme)
        }
        Mode::Help if areas.max_help_scroll() > 0 => {
            hints(&[("↑/↓", "scroll"), ("h", "close")], theme)
        }
        Mode::Help => hints(&[("h", "close")], theme),
        Mode::Filter => {
            let mut spans = vec![Span::styled("filter ", prompt)];
            for (i, pane) in app.panes().iter().enumerate() {
                let style = if app.stream().is_hidden(i) {
                    Style::new().fg(theme.border).crossed_out()
                } else {
                    Style::new().fg(app.color(i))
                };
                let number = if i < 9 {
                    format!("{} ", i + 1)
                } else {
                    String::new()
                };
                spans.push(Span::styled(number, style.bold()));
                spans.push(Span::styled(pane.name(), style));
                spans.push(Span::raw("   "));
            }
            spans.extend(hints(&[("f", "close")], theme));
            spans
        }
        Mode::Normal if search.is_active() => {
            let (label, style) = if search.count() == 0 {
                ("[no matches]".to_string(), Style::new().fg(theme.error))
            } else {
                (
                    format!("[{}/{}]", search.position(), search.count()),
                    prompt,
                )
            };
            let mut spans = vec![
                Span::styled(label, style),
                Span::styled(format!(" {}   ", search.query()), theme.muted),
            ];
            spans.extend(if compact {
                hints(&[("h", "help")], theme)
            } else {
                hints(&[("n", "next"), ("N", "prev"), ("esc", "clear")], theme)
            });
            spans
        }
        Mode::Normal if compact => hints(&[("h", "help")], theme),
        Mode::Normal if app.streaming() => hints(
            &[
                ("t", "tabs"),
                ("f", "filter"),
                ("↑/↓", "scroll"),
                ("c", "clear"),
                ("/", "search"),
                ("h", "help"),
                ("q", "quit"),
            ],
            theme,
        ),
        Mode::Normal => hints(
            &[
                ("tab", "switch"),
                ("↑/↓", "scroll"),
                ("r", "restart"),
                ("/", "search"),
                ("i", "input"),
                ("s", "stream"),
                ("h", "help"),
                ("q", "quit"),
            ],
            theme,
        ),
    }
}

fn hints(keys: &[(&'static str, &'static str)], theme: &Theme) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    for (i, (key, action)) in keys.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("   "));
        }
        spans.push(Span::styled(*key, Style::new().fg(theme.key).bold()));
        spans.push(Span::styled(format!(" {action}"), theme.hint));
    }
    spans
}

/// Right side of the footer: the scroll position and the input mode.
pub(super) fn status(app: &App, theme: &Theme) -> Line<'static> {
    let view = app.view();
    let mut spans = Vec::new();
    if app.streaming() && app.stream().is_filtered() {
        spans.push(Span::styled("◆ filtered ", theme.warn));
    }
    if view.has_unseen_output() {
        spans.push(Span::styled("↓ new output ", theme.warn));
    }
    let scrollback = view.screen().scrollback();
    if scrollback > 0 {
        spans.push(Span::styled(format!("↑{scrollback} "), theme.warn));
    }
    let (label, color) = match app.mode() {
        Mode::Normal if app.streaming() => (" STREAM ", theme.accent),
        Mode::Normal => (" NORMAL ", theme.accent),
        Mode::Filter => (" FILTER ", theme.warn),
        Mode::Help => (" HELP ", theme.accent),
        Mode::Search => (" SEARCH ", theme.warn),
        Mode::Input => (" INPUT ", theme.input),
        Mode::InputLiteral => (" INPUT ^A ", theme.input),
    };
    spans.push(Span::styled(label, Style::new().fg(Color::Black).bg(color)));
    Line::from(spans)
}
