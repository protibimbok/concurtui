# concurtui

Run several commands in parallel and switch between their output in a
full-screen TUI. A minimal, zero-config alternative to `concurrently`.

![concurtui switching between commands, searching output and showing the combined stream](assets/demo.gif)

Each command runs in its own pseudo-terminal, so colors, progress bars and
interactive programs work as they do in a normal terminal. One command's output
is shown at a time, next to a sidebar listing every command and its status.

## Install

### Quick install (Linux / macOS)

```sh
curl -fsSL https://raw.githubusercontent.com/protibimbok/concurtui/master/scripts/install.sh | bash
```

Downloads the release binary for your platform, verifies its checksum and
installs it to `/usr/local/bin` (sudo only if that isn't writable). Pass
`--install-dir ~/.local/bin` or `--version v1.0.0` after `bash -s --`.

### Quick install (Windows, PowerShell)

```powershell
irm https://raw.githubusercontent.com/protibimbok/concurtui/master/scripts/install.ps1 | iex
```

Installs to `%LOCALAPPDATA%\Programs\concurtui` and adds it to your user PATH.

### npm

```sh
npm i -g concurtui
```

Ships a prebuilt binary for Linux (x64, arm64), macOS (x64, arm64) and
Windows (x64); no Rust toolchain needed.

### Homebrew (macOS / Linux)

```sh
brew tap protibimbok/pkg-dist
brew install --cask concurtui
```

### apt (Debian / Ubuntu)

```sh
# One-time: install the signing key
curl -fsSL https://github.com/protibimbok/pkg-dist/raw/master/public.gpg \
  | sudo gpg --dearmor -o /usr/share/keyrings/protibimbok.gpg

# One-time: add the repository
echo "deb [signed-by=/usr/share/keyrings/protibimbok.gpg] https://protibimbok.github.io/pkg-dist/apt stable main" \
  | sudo tee /etc/apt/sources.list.d/protibimbok.list

sudo apt update
sudo apt install concurtui
```

### AUR (Arch Linux)

```sh
yay -S concurtui-bin
# or
paru -S concurtui-bin
```

### rpm (Fedora / RHEL / openSUSE) and Alpine

Download the `.rpm` or `.apk` from the
[latest release](https://github.com/protibimbok/concurtui/releases/latest), then:

```sh
sudo rpm -i concurtui_*_linux_amd64.rpm
sudo apk add --allow-untrusted concurtui_*_linux_amd64.apk
```

### Cargo

```sh
cargo install concurtui   # builds from source
```

Needs Rust 1.88 or newer.

### Manual

Every [release](https://github.com/protibimbok/concurtui/releases) has
`concurtui_<os>_<arch>.tar.gz` (`.zip` on Windows) archives and a
`checksums.txt`. Extract the binary anywhere on your PATH.

## Usage

```sh
concurtui "npm run dev" "npm run api" "cargo watch -x test"
concurtui -n web,api,test "npm run dev" "npm run api" "cargo watch -x test"
```

Each argument is one command, run with `sh -c` (`cmd /C` on Windows).
`-n/--names` sets the sidebar labels; without it, they show the command text.
Labels longer than 20 characters are cut short. `--title` adds a top row
with that text and the working directory. `--stream` starts in
[stream mode](#stream-mode).

`-c/--prefix-colors` sets the color each command is labelled with in the
sidebar and the stream, as a comma-separated list in command order:

```sh
concurtui -c "red,#23de43,rgb(255,136,0)" "npm run dev" "npm run api" "cargo watch -x test"
```

A color is a name (`black`, `red`, `green`, `yellow`, `blue`, `magenta`,
`cyan`, `white`, `gray`, or one of them with `Bright` added, as in
`redBright`), `#RRGGBB`, `rgb(R,G,B)`, `ansi256(N)`, or `auto` for the next
color concurtui would have picked. With more commands than colors, the last
color is used for the rest.

`-p/--prefix` sets what the lines of the [stream](#stream-mode) are labelled
with: `name` (the default), `index`, `command`, `pid`, `time`, `none` for no
label at all, or a template mixing text with those in braces:

```sh
concurtui --stream -p "{time} {name}" -n web,api "npm run dev" "npm run api"
```

`{index}` counts from 0, `{command}` is cut short like a sidebar label, and
`{time}` is when the line arrived.

`-t/--timestamp-format` sets how `{time}` is written, using the
[Unicode date field symbols](https://www.unicode.org/reports/tr35/tr35-dates.html#Date_Field_Symbol_Table);
the default is `yyyy-MM-dd HH:mm:ss.SSS`:

```sh
concurtui --stream -p time -t "HH:mm:ss" "npm run dev" "npm run api"
```

The supported letters are `y` (year), `Q` (quarter), `M` (month), `d` (day),
`D` (day of the year), `E` (weekday), `a` (AM/PM), `h` `H` `K` `k` (hour),
`m` (minute), `s` (second), `S` (fraction of a second) and `O` or `ZZZZ`
(offset from GMT). Month and weekday names are in English. Other letters go
in single quotes, as in `HH'h'mm`.

`-s/--success` picks the commands that must exit with code 0 for concurtui to
exit with 0 rather than 1: `all` (the default), `first`, `last`,
`command-{name|index}` or `!command-{name|index}`. Commands still running
when you quit are stopped by concurtui and don't count as failures. Naming a
command that doesn't exist is an error, and nothing is started.

`-k/--kill-others` stops the other commands as soon as one exits, whatever
its exit code, and concurtui then quits. The commands it stops do count as
failed, so with the default `--success all` the exit code is 1; pair it with
`--success first` or `--success command-{name|index}` to take the result from
the command that finished.

`--kill-others-on-fail` does the same, but only when a command exits with a
non-zero code; commands that exit cleanly leave the others running.

Both send the other commands `SIGTERM` and wait for them to exit.
`--kill-signal` sends `SIGKILL`, `SIGINT`, `SIGHUP` or `SIGQUIT` instead, and
`--kill-timeout` is the number of milliseconds they get before being killed
with `SIGKILL`; without it they are given as long as they take. On Windows
there are no signals: the process tree is killed outright.

The sidebar marks each command as starting (a spinner), running (its number),
exited successfully (green `✓`) or failed (red `✕`); the exit code is shown
above the output. Exited commands keep their output on screen until you
restart them or quit.

A scrollbar appears once a command has more output than fits, and the bottom
line lists the keys that apply and tells you when new output arrived while you
were scrolled up. On terminals too small for the sidebar, only the current
command's output is shown, under a row with its name and status, and the
bottom line just points at the help (`h`).

## Keybindings

| Key                             | Action                                       |
| ------------------------------- | -------------------------------------------- |
| `Tab` / `Shift+Tab`, `1`–`9`    | Switch to the next / previous / nth command  |
| Click on a sidebar entry        | Switch to that command                       |
| `r`                             | Restart the current command                  |
| `c`                             | Clear the current command's output           |
| `s` / `t`                       | Stream mode / back to one command at a time  |
| `f`                             | Choose the commands the stream shows         |
| `↑` / `↓`, `k` / `j`            | Scroll one line                              |
| `PgUp` / `PgDn`, mouse wheel    | Scroll one page / three lines                |
| Click / drag the scrollbar      | Jump to that part of the output              |
| `g` / `G`                       | Scroll to the top / bottom                   |
| `/`                             | Search the current command's output          |
| `n` / `N`                       | Next / previous match                        |
| `i`                             | Input mode: send keystrokes to the command   |
| `h`                             | Show / hide the list of keys                 |
| `q`, `Ctrl+C`                   | Quit                                         |

Search ignores case and marks matches as you type. `Enter` keeps the search
and jumps to the most recent match; `Esc` cancels it, or clears it afterwards.

In input mode every key goes to the current command, including `Ctrl+C`.
`Esc` returns to normal mode. To send `Esc` itself to the command, press
`Ctrl+A` then `Esc` (`Ctrl+A` twice sends `Ctrl+A`).

### Stream mode

`s` shows the output of every command in one log, in the order it arrived,
with each line labelled by its command. The log takes the sidebar's place.
Scrolling and search work on it, and `c` clears it. `t` returns to the command
you were on; picking a command with a number key or `Tab` leaves stream mode
too.

`f` filters the log: the bottom line lists the commands, `1`–`9` hide or show
a command's lines, and `f` or `Esc` closes the filter. At least one command
stays shown.

The log is made of whole lines of text with their colors, so progress bars
show up once they finish a line, and full-screen programs are better watched
on their own. Input mode and restart apply to a single command and are not
available here.

### Without a terminal

When the output is piped or redirected, as in `concurtui "npm test" > log` or
in CI, there is no interface. The stream is printed line by line as it
arrives, without colors, and concurtui exits once every command has. The
options work as they do otherwise; keys don't, so there is no restart, filter
or input mode.

## Quitting

concurtui quits when you press `q` or `Ctrl+C`, and by itself once every
command has exited.

On quit, the output is printed to the terminal, so it stays in the scrollback:
the log as it was shown if you quit in stream mode, and otherwise every
command's output in turn, each under its name.

On quit, every command's process group gets `SIGTERM` and has 3 seconds to
exit before being killed with `SIGKILL`. On Windows the process tree is
killed.

On Linux and macOS, `SIGINT`, `SIGTERM` and `SIGHUP` quit the same way: the
terminal is restored and the commands are stopped. This is also what `Ctrl+C`
does without a terminal. The exit code is then 128 plus the signal's number,
such as 130 for `SIGINT`, whatever `--success` says.
