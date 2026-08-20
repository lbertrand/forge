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

#[cfg(unix)]
pub fn flush_stdin() {
    use std::os::unix::io::AsRawFd;
    let fd = std::io::stdin().as_raw_fd();
    unsafe {
        if libc::isatty(fd) == 1 {
            let pgrp = libc::getpgrp();
            let tcpgrp = libc::tcgetpgrp(fd);
            if tcpgrp == pgrp {
                libc::tcflush(fd, libc::TCIFLUSH);
            }
        }
    }
}

#[cfg(not(unix))]
pub fn flush_stdin() {}
