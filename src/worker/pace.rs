//! How many messages to change in one command, by how fast the server takes
//! them.
//!
//! Yahoo moves about ten messages a second whatever the size of the command,
//! and says nothing until all of them are done (#896). Three hundred in one
//! command were half a minute of silence on a quick day; on a slow one they
//! ran into the connection's timeout, and the move was given up. So there a
//! run starts small and goes by what the commands before it took. Every other
//! server gets the same large number each time.

use std::time::Duration;

/// What one command should take.
const AIM: Duration = Duration::from_secs(5);

/// The fewest messages in a command: below this, the round trips cost more
/// than the work.
const FEWEST: usize = 10;

/// How many a command may grow by over the one before.
const GROWTH: usize = 4;

/// The size of the next command of a run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pace {
    next: usize,
    most: usize,
    steady: bool,
}

impl Pace {
    /// A run on Yahoo, whose commands never take more than `most` messages.
    pub(crate) fn up_to(most: usize) -> Self {
        Self {
            next: most.min(50),
            most,
            steady: false,
        }
    }

    /// A run on any other server: `n` messages in every command.
    pub(crate) fn steady(n: usize) -> Self {
        Self {
            next: n,
            most: n,
            steady: true,
        }
    }

    /// How many messages to take next.
    pub(crate) fn size(&self) -> usize {
        self.next
    }

    /// The last command took `elapsed` over `n` messages.
    pub(crate) fn took(&mut self, n: usize, elapsed: Duration) {
        if n == 0 || self.steady {
            return;
        }
        let fits = AIM.as_secs_f64() / (elapsed.as_secs_f64() / n as f64).max(1e-6);
        // A short last chunk says how fast the server is, not how many to
        // take: growth goes by the size aimed at.
        self.next = (fits as usize)
            .clamp(FEWEST, self.next.max(FEWEST) * GROWTH)
            .min(self.most);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(s: f64) -> Duration {
        Duration::from_secs_f64(s)
    }

    /// Yahoo's pace: ten a second, so about fifty at a time.
    #[test]
    fn a_slow_server_gets_small_commands() {
        let mut pace = Pace::up_to(500);
        for _ in 0..5 {
            let n = pace.size();
            pace.took(n, secs(n as f64 * 0.1));
        }
        assert!((45..=55).contains(&pace.size()), "{}", pace.size());
        // Six times slower still: far from the connection's minute.
        pace.took(50, secs(30.0));
        assert_eq!(pace.size(), FEWEST);
        // And back up once it recovers.
        pace.took(10, secs(0.5));
        assert_eq!(pace.size(), 40);
    }

    /// On a quick day it is at full size by the third command.
    #[test]
    fn a_quick_day_gets_large_commands() {
        let mut pace = Pace::up_to(500);
        let mut sizes = Vec::new();
        for _ in 0..4 {
            sizes.push(pace.size());
            pace.took(pace.size(), secs(0.2));
        }
        assert_eq!(sizes, [50, 200, 500, 500]);
        pace.took(500, Duration::ZERO);
        assert_eq!(pace.size(), 500);
    }

    /// Any other server gets the same number whatever it takes.
    #[test]
    fn other_servers_keep_one_size() {
        let mut pace = Pace::steady(500);
        for s in [0.1, 30.0, 0.0] {
            assert_eq!(pace.size(), 500);
            pace.took(500, secs(s));
        }
        assert_eq!(pace.size(), 500);
    }
}
