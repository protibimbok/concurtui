mod app;
mod color;
mod pane;
mod prefix;
mod process;
mod search;
mod size;
mod stream;
mod success;
mod timestamp;
mod ui;
mod view;

use std::io::{self, IsTerminal, Stdout, Write};
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Result;
use clap::error::ErrorKind;
use clap::{CommandFactory, Parser};
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use app::{App, Kill, KillOthers, Msg, Options};
use color::PrefixColors;
use prefix::Prefix;
use process::Signal;
use success::Success;
use timestamp::Timestamp;
use ui::Theme;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Tab labels, comma-separated and in command order [default: the command text]
    #[arg(short, long, value_delimiter = ',', value_name = "NAME")]
    names: Vec<String>,

    /// What the stream's lines are labelled with: index, name, command, pid,
    /// time, none, or a template such as "{time} {name}"
    #[arg(short, long, default_value = "name", value_name = "PREFIX")]
    prefix: Prefix,

    /// Format of {time} in the prefix, in Unicode date field symbols
    #[arg(
        short,
        long,
        default_value = "yyyy-MM-dd HH:mm:ss.SSS",
        value_name = "FORMAT"
    )]
    timestamp_format: Timestamp,

    /// Colors of the commands' labels, comma-separated and in command order;
    /// the last one is repeated: auto, a name such as red or redBright,
    /// #RRGGBB, rgb(R,G,B) or ansi256(N)
    #[arg(short = 'c', long, default_value = "auto", value_name = "COLORS")]
    prefix_colors: PrefixColors,

    /// Which commands must exit with code 0 for concurtui to do so too: all,
    /// first, last, command-{name|index} or !command-{name|index}
    #[arg(short, long, default_value = "all", value_name = "POLICY")]
    success: Success,

    /// Stops the other commands as soon as one exits
    #[arg(short, long)]
    kill_others: bool,

    /// Stops the other commands as soon as one exits with a non-zero code
    #[arg(long)]
    kill_others_on_fail: bool,

    /// Signal sent to the other commands by --kill-others and
    /// --kill-others-on-fail: SIGTERM, SIGKILL, SIGINT, SIGHUP or SIGQUIT
    #[arg(
        long,
        visible_alias = "ks",
        default_value = "SIGTERM",
        value_name = "SIGNAL"
    )]
    kill_signal: Signal,

    /// Milliseconds the other commands get to exit after that signal before
    /// being killed with SIGKILL [default: no limit]
    #[arg(long, value_name = "MS")]
    kill_timeout: Option<u64>,

    /// Adds a top row showing this text and the working directory
    #[arg(long)]
    title: Option<String>,

    /// Starts in stream mode: every command's output in one log
    #[arg(long)]
    stream: bool,

    /// Commands to run, each one quoted as a single argument
    #[arg(required = true, value_name = "COMMAND")]
    commands: Vec<String>,
}

type Term = Terminal<CrosstermBackend<Stdout>>;

/// Minimum time between two redraws (about 60 fps).
const FRAME: Duration = Duration::from_millis(16);

const QUEUE: usize = 256;

/// The size commands are told their terminal has when there is none.
const PIPED_SIZE: (u16, u16) = (80, 24);

fn main() -> Result<ExitCode> {
    let cli = Cli::parse();
    if let Err(message) = cli.success.check(&cli.names, cli.commands.len()) {
        Cli::command()
            .error(ErrorKind::ValueValidation, message)
            .exit();
    }
    let (tx, rx) = mpsc::sync_channel(QUEUE);
    let interactive = io::stdout().is_terminal();
    #[cfg(unix)]
    watch_signals(tx.clone())?;

    let kill = Kill {
        others: match (cli.kill_others, cli.kill_others_on_fail) {
            (true, _) => KillOthers::Always,
            (false, true) => KillOthers::OnFail,
            (false, false) => KillOthers::Never,
        },
        signal: cli.kill_signal,
        timeout: cli
            .kill_timeout
            .filter(|&ms| ms > 0)
            .map(Duration::from_millis),
    };
    let mut app = App::new(
        &cli.commands,
        &cli.names,
        Options {
            title: cli.title,
            interactive,
            streaming: cli.stream || !interactive,
            kill,
            colors: cli
                .prefix_colors
                .resolve(cli.commands.len(), Theme::detect()),
            prefix: cli.prefix,
            timestamp: cli.timestamp_format,
        },
        if interactive {
            crossterm::terminal::size()?
        } else {
            PIPED_SIZE
        },
        tx.clone(),
    )?;

    if interactive {
        // The TUI is left at the end of this block, before `app` is dropped and
        // stops the commands, so a slow shutdown doesn't look like a hang.
        {
            let mut tui = Tui::enter()?;
            run(&mut tui.terminal, &mut app, tx, &rx)
        }?;
        io::stdout().write_all(&app.transcript())?;
    } else {
        pipe(&mut app, &rx)?;
    }
    if let Some(signal) = app.signal() {
        // What a shell reports for a program that died of this signal.
        return Ok(ExitCode::from(u8::try_from(128 + signal).unwrap_or(1)));
    }
    let met = cli.success.met(&cli.names, cli.commands.len(), app.exits());
    Ok(if met {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[cfg(unix)]
fn watch_signals(tx: SyncSender<Msg>) -> Result<()> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

    let mut signals = signal_hook::iterator::Signals::new([SIGHUP, SIGINT, SIGTERM])?;
    thread::spawn(move || {
        if let Some(signal) = signals.forever().next() {
            let _ = tx.send(Msg::Signal(signal));
        }
    });
    Ok(())
}

/// Without a terminal there is no TUI: the stream is printed as it arrives.
fn pipe(app: &mut App, rx: &Receiver<Msg>) -> Result<()> {
    let mut out = io::stdout().lock();
    while !app.should_quit() {
        let Ok(msg) = rx.recv() else { break };
        // Written after every message: the stream only keeps so many lines.
        for msg in std::iter::once(msg).chain(rx.try_iter().take(1024)) {
            app.handle(msg);
            out.write_all(&app.take_plain())?;
        }
        out.flush()?;
    }
    Ok(())
}

fn run(
    terminal: &mut Term,
    app: &mut App,
    input_tx: SyncSender<Msg>,
    rx: &Receiver<Msg>,
) -> Result<()> {
    thread::spawn(move || {
        while let Ok(event) = event::read() {
            if input_tx.send(Msg::Input(event)).is_err() {
                break;
            }
        }
    });

    let theme = Theme::detect();
    let mut dirty = true;
    let mut last_draw: Option<Instant> = None;
    let mut animating = false;
    while !app.should_quit() {
        let wait = last_draw.map_or(Duration::ZERO, |t| FRAME.saturating_sub(t.elapsed()));
        if dirty && wait.is_zero() {
            animating = app.animating();
            terminal.draw(|frame| ui::draw(frame, app, theme))?;
            last_draw = Some(Instant::now());
            dirty = false;
        }

        // Block until something happens; if a redraw is pending, only until
        // the next frame is due, and while a spinner is turning, only until
        // its next step.
        let timeout = if dirty {
            Some(wait.max(Duration::from_millis(1)))
        } else {
            animating.then_some(ui::SPINNER_FRAME)
        };
        let msg = match timeout {
            Some(timeout) => match rx.recv_timeout(timeout) {
                Ok(msg) => msg,
                Err(RecvTimeoutError::Timeout) => {
                    dirty = true;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            },
            None => match rx.recv() {
                Ok(msg) => msg,
                Err(_) => break,
            },
        };
        dirty |= app.handle(msg);
        // Drain whatever else is queued so bursts of output cost one redraw.
        for msg in rx.try_iter().take(1024) {
            dirty |= app.handle(msg);
        }
    }

    Ok(())
}

/// The terminal in TUI mode. Dropping it restores the terminal, whichever way
/// the program leaves the TUI.
struct Tui {
    terminal: Term,
}

impl Tui {
    fn enter() -> Result<Self> {
        // Restore the terminal before the default hook prints the panic message.
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore_terminal();
            default_hook(info);
        }));

        // Built first, so a failure half way through still restores the terminal.
        let tui = Self {
            terminal: Terminal::new(CrosstermBackend::new(io::stdout()))?,
        };
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen, EnableMouseCapture)?;
        Ok(tui)
    }
}

impl Drop for Tui {
    fn drop(&mut self) {
        restore_terminal();
    }
}

fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(
        io::stdout(),
        DisableMouseCapture,
        LeaveAlternateScreen,
        crossterm::cursor::Show
    );
}
