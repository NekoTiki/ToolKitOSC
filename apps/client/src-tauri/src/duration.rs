pub fn text(ms: impl Into<u64>) -> String {
    let ms = ms.into();
    let hundredths = (ms + 5) / 10;
    if hundredths < 6000 {
        return format!("{}s", hundredths as f64 / 100.0);
    }
    let total = (ms + 500) / 1000;
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    match (hours, minutes, seconds) {
        (0, _, 0) => format!("{minutes}m"),
        (0, ..) => format!("{minutes}m {seconds}s"),
        (_, 0, _) => format!("{hours}h"),
        _ => format!("{hours}h {minutes}m")
    }
}

pub fn seconds(seconds: impl Into<u64>) -> String {
    text(seconds.into() * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_then_minutes_then_hours() {
        let shown = [0u64, 250, 1500, 45_000, 59_994, 59_996, 60_000, 90_000, 300_000, 3_600_000, 3_900_000].map(text);
        assert_eq!(shown, ["0s", "0.25s", "1.5s", "45s", "59.99s", "1m", "1m", "1m 30s", "5m", "1h", "1h 5m"]);
        assert_eq!(seconds(90u64), "1m 30s");
    }
}
