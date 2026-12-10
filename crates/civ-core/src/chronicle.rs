//! The chronicle: 15 event kinds recorded as the world's own history.

pub const EVENT_KINDS: usize = 15;

pub const EV_BIRTH: u8 = 0;
pub const EV_DEATH: u8 = 1;
pub const EV_TRIBE_FORMED: u8 = 2;
pub const EV_TRIBE_JOINED: u8 = 3;
pub const EV_SETTLEMENT: u8 = 4;
pub const EV_ERA: u8 = 5;
pub const EV_TECH: u8 = 6;
pub const EV_BORROW: u8 = 7;
pub const EV_WAR_BEGIN: u8 = 8;
pub const EV_WAR_END: u8 = 9;
pub const EV_CIV_BORN: u8 = 10;
pub const EV_CIV_FELL: u8 = 11;
pub const EV_PLAGUE: u8 = 12;
pub const EV_METEOR: u8 = 13;
pub const EV_DIVINE: u8 = 14;

pub const EVENT_NAMES: [&str; EVENT_KINDS] = [
    "birth",
    "death",
    "tribe formed",
    "tribe joined",
    "settlement founded",
    "era advanced",
    "tech discovered",
    "word borrowed",
    "war began",
    "war ended",
    "civilization born",
    "civilization fell",
    "plague",
    "meteor",
    "divine act",
];

#[derive(Clone, Copy, Debug)]
pub struct ChronicleEvent {
    pub tick: u32,
    pub kind: u8,
    pub x: u16,
    pub y: u16,
    /// Subject id: agent / tribe / civ / tech+1 depending on kind.
    pub subject: u32,
    /// Secondary subject (partner tribe, parent agent, ...).
    pub object: u32,
}

/// Ring buffer of recent history (kept small: the frontend shows the tail).
pub const CHRONICLE_CAP: usize = 512;

#[derive(Clone)]
pub struct Chronicle {
    pub events: Vec<ChronicleEvent>,
    /// Births / deaths in the last window, for the stats panel.
    pub births_recent: u32,
    pub deaths_recent: u32,
    /// Counters since genesis.
    pub total_births: u32,
    pub total_deaths: u32,
    pub wars_begun: u32,
    pub words_borrowed: u32,
}

impl Chronicle {
    pub fn new() -> Chronicle {
        Chronicle {
            events: Vec::new(),
            births_recent: 0,
            deaths_recent: 0,
            total_births: 0,
            total_deaths: 0,
            wars_begun: 0,
            words_borrowed: 0,
        }
    }

    pub fn push(&mut self, tick: u32, kind: u8, x: u16, y: u16, subject: u32, object: u32) {
        if self.events.len() >= CHRONICLE_CAP {
            self.events.remove(0);
        }
        self.events.push(ChronicleEvent {
            tick,
            kind,
            x,
            y,
            subject,
            object,
        });
        match kind {
            EV_BIRTH => {
                self.births_recent += 1;
                self.total_births += 1;
            }
            EV_DEATH => {
                self.deaths_recent += 1;
                self.total_deaths += 1;
            }
            EV_WAR_BEGIN => self.wars_begun += 1,
            EV_BORROW => self.words_borrowed += 1,
            _ => {}
        }
    }

    /// Called every stats window so "recent" stays recent.
    pub fn roll_window(&mut self) {
        self.births_recent = 0;
        self.deaths_recent = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_keeps_tail_and_counts() {
        let mut c = Chronicle::new();
        for i in 0..(CHRONICLE_CAP + 40) as u32 {
            c.push(i, if i % 2 == 0 { EV_BIRTH } else { EV_DEATH }, 1, 1, i, 0);
        }
        assert_eq!(c.events.len(), CHRONICLE_CAP);
        assert_eq!(c.events[0].tick, 40, "oldest event should have been evicted");
        assert_eq!(c.total_births, (CHRONICLE_CAP as u32 + 40 + 1) / 2);
        assert_eq!(c.total_deaths, (CHRONICLE_CAP as u32 + 40) / 2);
    }
}
