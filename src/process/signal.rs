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
    pub(super) fn number(self) -> libc::c_int {
        match self {
            Self::Term => libc::SIGTERM,
            Self::Kill => libc::SIGKILL,
            Self::Int => libc::SIGINT,
            Self::Hup => libc::SIGHUP,
            Self::Quit => libc::SIGQUIT,
        }
    }
}

/// Sends `signal` to the command's whole process group.
#[cfg(unix)]
pub(super) fn signal_group(pid: u32, signal: libc::c_int) {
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

/// Whether anything is left in the command's process group.
#[cfg(unix)]
pub(super) fn group_alive(pid: u32) -> bool {
    let Ok(group) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: as in `signal_group`; signal 0 sends nothing and only checks.
    unsafe { libc::kill(-group, 0) == 0 }
}
