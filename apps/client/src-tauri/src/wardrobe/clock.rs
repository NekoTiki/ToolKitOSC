use std::time::{Duration, Instant};

const KEPT_ON: Duration = Duration::from_secs(60);
const SAVE_EVERY: Duration = Duration::from_secs(60);
const LONGEST_GAP: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct Clock {
    current: Option<Current>
}

struct Current {
    avatar: String,
    seen: Instant,
    worn: Duration,
    unsaved: Duration
}

impl Current {
    fn take(&mut self) -> Option<(String, u64)> {
        if self.worn < KEPT_ON || self.unsaved.is_zero() {
            return None;
        }
        Some((self.avatar.clone(), std::mem::take(&mut self.unsaved).as_millis() as u64))
    }
}

impl Clock {
    pub fn seen(&mut self, avatar: &str, now: Instant) -> Option<(String, u64)> {
        match &mut self.current {
            Some(current) if current.avatar == avatar => {
                let gap = now.saturating_duration_since(current.seen);
                current.seen = now;
                if gap <= LONGEST_GAP {
                    current.worn += gap;
                    current.unsaved += gap;
                }
                if current.unsaved >= SAVE_EVERY { current.take() } else { None }
            }
            _ => {
                let left = self.stop();
                self.current = Some(Current { avatar: avatar.to_owned(), seen: now, worn: Duration::ZERO, unsaved: Duration::ZERO });
                left
            }
        }
    }

    pub fn stop(&mut self) -> Option<(String, u64)> {
        self.current.take()?.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wear(clock: &mut Clock, avatar: &str, from: Instant, seconds: u64) -> (Instant, Vec<(String, u64)>) {
        let saved = (0..=seconds / 2).filter_map(|tick| clock.seen(avatar, from + Duration::from_secs(tick * 2))).collect();
        (from + Duration::from_secs(seconds + 2), saved)
    }

    #[test]
    fn it_saves_every_minute_and_the_rest_when_you_change() {
        let mut clock = Clock::default();
        let (next, saved) = wear(&mut clock, "a", Instant::now(), 150);
        assert_eq!(saved, [("a".to_string(), 60_000), ("a".to_string(), 60_000)]);
        assert_eq!(clock.seen("b", next), Some(("a".to_string(), 30_000)));
    }

    #[test]
    fn trying_an_avatar_on_for_a_moment_is_left_out() {
        let mut clock = Clock::default();
        let (next, saved) = wear(&mut clock, "a", Instant::now(), 40);
        assert!(saved.is_empty());
        assert_eq!(clock.seen("b", next), None);
    }

    #[test]
    fn time_vrchat_was_closed_isnt_worn() {
        let mut clock = Clock::default();
        let (next, _) = wear(&mut clock, "a", Instant::now(), 70);
        assert_eq!(clock.seen("a", next + Duration::from_secs(3600)), None);
        assert_eq!(clock.stop(), Some(("a".to_string(), 10_000)));
        assert_eq!(clock.stop(), None);
    }
}
