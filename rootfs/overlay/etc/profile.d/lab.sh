export TERM=xterm-256color
export LANG=C.UTF-8
# Korea Standard Time without tzdata (POSIX TZ string)
export TZ=KST-9
export EDITOR=nano
# No network in the guest: cargo must not try to reach crates.io.
export CARGO_NET_OFFLINE=true
# The serial terminal on the web page is 100x30 (js/lab.js).
case "$(tty)" in /dev/ttyS*) stty rows 30 cols 100 ;; esac

alias ll='ls -l'
if [ "$(id -u)" = 0 ]; then
	PS1='webbrowser-lab:\w# '
else
	PS1='student@webbrowser-lab:\w\$ '
fi
export PS1
cd "$HOME"
# lab.dir=<dir> on the kernel command line: the page's start directory
dir=$(sed -n 's/.*lab\.dir=\([^ ]*\).*/\1/p' /proc/cmdline)
[ -n "$dir" ] && [ -d "$HOME/$dir" ] && cd "$HOME/$dir"
unset dir
# The compiler is ~300 MB of shared libraries served over 9p and fetched on
# first use.  Start fetching while the reader looks around, so the first
# "cargo build" does not wait for the whole download.
case "$(tty)" in /dev/ttyS*) (nice -n 10 rustc -V > /dev/null 2>&1 &) ;; esac
# /etc/rust-version is written by the image build ("rustc -V" itself would
# block the prompt until the download above is finished).
printf '\n  Browser Lab -- %s   %s\n\n' "$(cat /etc/rust-version 2>/dev/null || echo rustc)" "$(pwd)"
