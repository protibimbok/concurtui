//! Spawning commands inside pseudo-terminals.

use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::SyncSender;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, native_pty_system};

use crate::app::{Id, Msg};
use crate::size::PaneSize;

/// How long commands get to exit after being asked to, before being killed.
const GRACE: Duration = Duration::from_secs(3);

/// How often a command that exited is checked for output still on its way,
/// and how long at most: something it left running may keep printing.
const SETTLE: Duration = Duration::from_millis(10);
const DRAIN: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Term,
    Kill,
    Int,
    Hup,
    Quit,
}

impl std::str::FromStr for Signal {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "SIGTERM" => Ok(Self::Term),
            "SIGKILL" => Ok(Self::Kill),
            "SIGINT" => Ok(Self::Int),
            "SIGHUP" => Ok(Self::Hup),
            "SIGQUIT" => Ok(Self::Quit),
            _ => Err("expected SIGTERM, SIGKILL, SIGINT, SIGHUP or SIGQUIT".to_string()),
        }
    }
}

#[cfg(unix)]
impl Signal {
    fn number(self) -> libc::c_int {
        match self {
            Self::Term => libc::SIGTERM,
            Self::Kill => libc::SIGKILL,
            Self::Int => libc::SIGINT,
            Self::Hup => libc::SIGHUP,
            Self::Quit => libc::SIGQUIT,
        }
    }
}

#[derive(Default)]
struct Reading {
    chunks: AtomicUsize,
    holding: AtomicBool,
    done: AtomicBool,
}

impl Reading {
    /// Waits until the output has ended, or nothing has come for [`SETTLE`]:
    /// the pty stays open, and never ends, while anything else still has it.
    fn settle(&self) {
        let deadline = Instant::now() + DRAIN;
        let mut idle_at = None;
        while !self.done.load(Ordering::SeqCst) && Instant::now() < deadline {
            let chunks = self.chunks.load(Ordering::SeqCst);
            let now = (!self.holding.load(Ordering::SeqCst)).then_some(chunks);
            if now.is_some() && now == idle_at {
                break;
            }
            idle_at = now;
            thread::sleep(SETTLE);
        }
    }
}

/// A command running in its own PTY.
///
/// Output is sent to the main loop as [`Msg::Output`] by a reader thread, and
/// a waiter thread sends [`Msg::Exited`] once the child is gone.
pub struct Proc {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    pid: Option<u32>,
    /// Set by the waiter thread. `Pane::status` records the same fact for the
    /// UI, but it is only updated by the main loop, which isn't running while
    /// commands are being stopped.
    exited: Arc<AtomicBool>,
}

impl Proc {
    pub fn spawn(id: Id, command: &str, size: PaneSize, tx: SyncSender<Msg>) -> Result<Self> {
        let pair = native_pty_system()
            .openpty(size.into())
            .context("failed to open a pty")?;
        let mut child = pair
            .slave
            .spawn_command(shell_command(command))
            .with_context(|| format!("failed to spawn `{command}`"))?;
        // Only the child should hold the slave end, so reads hit EOF when it exits.
        drop(pair.slave);

        let killer = child.clone_killer();
        let pid = child.process_id();
        let exited = Arc::new(AtomicBool::new(false));
        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;

        let out_tx = tx.clone();
        let reading = Arc::new(Reading::default());
        let progress = reading.clone();
        thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        progress.holding.store(true, Ordering::SeqCst);
                        progress.chunks.fetch_add(1, Ordering::SeqCst);
                        let bytes = buf[..n].to_vec();
                        let sent = out_tx.send(Msg::Output { id, bytes });
                        progress.holding.store(false, Ordering::SeqCst);
                        if sent.is_err() {
                            break;
                        }
                    }
                }
            }
            progress.done.store(true, Ordering::SeqCst);
        });

        let exited_flag = exited.clone();
        thread::spawn(move || {
            let code = child.wait().map_or(1, |status| status.exit_code());
            exited_flag.store(true, Ordering::SeqCst);
            reading.settle();
            let _ = tx.send(Msg::Exited { id, code });
        });

        Ok(Self {
            master: pair.master,
            writer,
            killer,
            pid,
            exited,
        })
    }

    /// Sends input to the command, as if typed into its terminal.
    pub fn write(&mut self, bytes: &[u8]) {
        let _ = self
            .writer
            .write_all(bytes)
            .and_then(|()| self.writer.flush());
    }

    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    pub fn resize(&self, size: PaneSize) {
        let _ = self.master.resize(size.into());
    }

    pub fn is_running(&self) -> bool {
        !self.exited.load(Ordering::SeqCst)
    }

    /// Sends `signal` to the command and everything it started.
    pub fn signal(&mut self, signal: Signal) {
        let Some(pid) = self.pid else {
            return self.kill();
        };
        #[cfg(unix)]
        signal_group(pid, signal.number());
        // Windows has no process groups and no signals. `taskkill` without
        // `/F` only posts a close message to windows, which console programs
        // never see, so the tree is killed outright whatever the signal, and
        // the grace period only covers the time that takes.
        #[cfg(windows)]
        let _ = signal;
        #[cfg(windows)]
        {
            let killed = std::process::Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
            if !killed.is_ok_and(|status| status.success()) {
                self.kill();
            }
        }
    }

    /// Forcefully kills the command (and on Unix its process group).
    pub fn kill(&mut self) {
        #[cfg(unix)]
        if let Some(pid) = self.pid {
            signal_group(pid, libc::SIGKILL);
        }
        let _ = self.killer.kill();
    }
}

/// Sends `signal` to the command's whole process group.
#[cfg(unix)]
fn signal_group(pid: u32, signal: libc::c_int) {
    let Ok(group) = libc::pid_t::try_from(pid) else {
        return;
    };
    // SAFETY: `kill` takes plain integers and has no memory-safety
    // requirements. The pty starts each command as a session leader, so its
    // pid is also its process group id, and a negative pid targets the group.
    unsafe {
        libc::kill(-group, signal);
    }
}

/// A command never outlives its `Proc`, so an early return can't leave one
/// running in the background.
impl Drop for Proc {
    fn drop(&mut self) {
        stop_all([self]);
    }
}

/// Stops every running command: terminate, wait up to [`GRACE`], then kill.
pub fn stop_all<'a>(procs: impl IntoIterator<Item = &'a mut Proc>) {
    let mut running: Vec<_> = procs.into_iter().filter(|p| p.is_running()).collect();
    for proc in &mut running {
        proc.signal(Signal::Term);
    }
    let deadline = Instant::now() + GRACE;
    while running.iter().any(|p| p.is_running()) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    for proc in running {
        if proc.is_running() {
            proc.kill();
        }
    }
}

fn shell_command(command: &str) -> CommandBuilder {
    #[cfg(windows)]
    let mut cmd = {
        let mut cmd = CommandBuilder::new("cmd");
        cmd.args(["/C", command]);
        cmd
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut cmd = CommandBuilder::new("sh");
        cmd.args(["-c", command]);
        cmd.env("TERM", "xterm-256color");
        cmd
    };
    if let Ok(dir) = std::env::current_dir() {
        cmd.cwd(dir);
    }
    cmd
}
