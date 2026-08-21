use std::time::SystemTime;

pub trait Clock: Send + Sync {
    fn now_secs(&self) -> u64;

    fn timestamp_formatted(&self) -> String {
        let secs = self.now_secs();
        let mins = (secs / 60) % 60;
        let hours = (secs / 3600) % 24;
        format!("{:02}:{:02}:{:02}", hours, mins, secs % 60)
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_secs(&self) -> u64 {
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FixedClock {
    pub seconds: u64,
}

impl FixedClock {
    #[must_use]
    pub fn new(seconds: u64) -> Self {
        Self { seconds }
    }
}

impl Clock for FixedClock {
    fn now_secs(&self) -> u64 {
        self.seconds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_clock_returns_valid_timestamp() {
        let clock = SystemClock;
        assert!(clock.now_secs() > 0);
        let formatted = clock.timestamp_formatted();
        assert_eq!(formatted.len(), 8); // HH:MM:SS format
    }

    #[test]
    fn test_fixed_clock_returns_deterministic_timestamp() {
        let clock = FixedClock::new(3665); // 01:01:05 UTC
        assert_eq!(clock.now_secs(), 3665);
        assert_eq!(clock.timestamp_formatted(), "01:01:05");
    }
}
