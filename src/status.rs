//! The Agent's status as the control channel reports it
//! (`ok phase=idle paused=false busy=false transfers=0 server=wss://… detail=…`).

/// Parsed status line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub phase: String,
    pub paused: bool,
    pub busy: bool,
    pub transfers: usize,
    pub server: String,
    pub detail: String,
}

impl Status {
    /// Parses a reply; `None` for errors and unknown formats.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let rest = line.trim().strip_prefix("ok ")?;
        // `detail` is last and may contain spaces.
        let (fields, detail) = rest.split_once(" detail=").unwrap_or((rest, ""));
        let mut s = Self {
            detail: detail.to_owned(),
            ..Self::default()
        };
        for kv in fields.split(' ') {
            let (k, v) = kv.split_once('=')?;
            match k {
                "phase" => v.clone_into(&mut s.phase),
                "paused" => s.paused = v == "true",
                "busy" => s.busy = v == "true",
                "transfers" => s.transfers = v.parse().unwrap_or(0),
                "server" => v.clone_into(&mut s.server),
                _ => {}
            }
        }
        (!s.phase.is_empty()).then_some(s)
    }

    /// One line for the tray tooltip and menu.
    #[must_use]
    pub fn summary(&self) -> String {
        let what = match self.phase.as_str() {
            "syncing" => "Syncing…",
            "idle" => "Up to date",
            "connecting" => "Connecting…",
            "waiting" => "Server unreachable, retrying",
            "paused" => "Background sync paused",
            other => other,
        };
        match self.transfers {
            0 => what.to_owned(),
            1 => format!("{what} · sending 1 file"),
            n => format!("{what} · sending {n} files"),
        }
    }

    /// The web UI's address from the Server's sync URL (`wss://host:port/api/v1/sync`).
    #[must_use]
    pub fn web_url(&self) -> Option<String> {
        let (scheme, rest) = self.server.split_once("://")?;
        let host = rest.split('/').next().filter(|h| !h.is_empty())?;
        let http = if scheme == "ws" { "http" } else { "https" };
        Some(format!("{http}://{host}/"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_status_line() {
        let s = Status::parse(
            "ok phase=waiting paused=false busy=true transfers=2 server=wss://nas.example:8481/api/v1/sync detail=connect failed: timed out",
        )
        .expect("parses");
        assert_eq!(s.phase, "waiting");
        assert!(s.busy && !s.paused);
        assert_eq!(s.transfers, 2);
        assert_eq!(s.detail, "connect failed: timed out");
        assert_eq!(s.web_url().as_deref(), Some("https://nas.example:8481/"));
        assert_eq!(
            s.summary(),
            "Server unreachable, retrying · sending 2 files"
        );
    }

    #[test]
    fn rejects_errors() {
        assert_eq!(Status::parse("error unknown command"), None);
        assert_eq!(Status::parse(""), None);
    }
}
