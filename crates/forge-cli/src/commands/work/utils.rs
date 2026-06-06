use std::time::SystemTime;

pub fn timestamp() -> String {
    let now = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    let mins = (secs / 60) % 60;
    let hours = (secs / 3600) % 24;
    format!("{:02}:{:02}:{:02}", hours, mins, secs % 60)
}

pub fn timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn contains_status_code(msg: &str, code: &str) -> bool {
    let mut start = 0;
    while let Some(idx) = msg[start..].find(code) {
        let abs_idx = start + idx;
        let pre_char = if abs_idx > 0 {
            msg.as_bytes().get(abs_idx - 1).copied()
        } else {
            None
        };
        let post_char = msg.as_bytes().get(abs_idx + code.len()).copied();

        let pre_is_alphanumeric = pre_char.map(|b| b.is_ascii_alphanumeric()).unwrap_or(false);
        let post_is_alphanumeric = post_char
            .map(|b| b.is_ascii_alphanumeric())
            .unwrap_or(false);

        if !pre_is_alphanumeric && !post_is_alphanumeric {
            return true;
        }
        start = abs_idx + 1;
    }
    false
}
