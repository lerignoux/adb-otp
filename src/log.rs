//! stdout/stderr only. Nothing is ever written to a file: the terminal scrollback is
//! the whole history, and it disappears with the terminal.

pub struct Log {
    /// 0 = plain, 1 = `-v`, 2 = `-vv` (also dumps raw command output).
    pub level: u8,
}

impl Log {
    pub fn plain(&self, msg: &str) {
        println!("{msg}");
    }

    /// Emitted for operator-facing problems.
    pub fn error(&self, msg: &str) {
        eprintln!("error: {msg}");
    }

    /// Emitted from `-v` upwards.
    pub fn detail(&self, msg: &str) {
        if self.level >= 1 {
            println!("{msg}");
        }
    }

    /// Emitted from `-vv` upwards: raw tool output, message bodies, anything verbose.
    pub fn dump(&self, msg: &str) {
        if self.level >= 2 {
            println!("{msg}");
        }
    }
}
