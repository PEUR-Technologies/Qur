//! Start when usage resets (decision 76): New Agent Tasks lined up for when
//! the Claude plan's session limit resets. They wait in the sidebar, are saved
//! with the tasks, and start by themselves a minute after the reset (at
//! launch if Qur was closed then). Their worktree is made when they start.

use super::*;
use qur_agents::WaitingTask;
use super::tasks::first_line;

/// Slack after the reset, so the plan has surely reset when the task starts.
const SLACK: u64 = 60;

impl Workspace {
    /// The dialog's "Start when usage resets" chip. Turning it on reads the
    /// reset time from `/usage` (under a second), which the chip then shows.
    pub(super) fn toggle_wait_reset(&mut self, cx: &mut Context<Self>) {
        let Some(Overlay::NewTask { wait, .. }) = &mut self.overlay else { return };
        if wait.take().is_some() {
            return cx.notify();
        }
        *wait = Some(None);
        cx.notify();
        let bg = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let at = bg.spawn(async { super::top_bar::usage_text().and_then(|t| reset_at(&t, qur_agents::now_secs())) }).await;
            this.update(cx, |this, cx| {
                let Some(Overlay::NewTask { wait: wait @ Some(None), .. }) = &mut this.overlay else { return };
                *wait = at.map(Some);
                if at.is_none() {
                    this.flash("Couldn't read when your Claude plan resets (claude /usage), so the task can't wait for it", cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Line a New Agent Task up for `w.at` (its `id` is given here).
    pub(super) fn queue_task(&mut self, mut w: WaitingTask, window: &mut Window, cx: &mut Context<Self>) {
        let now = qur_agents::now_secs();
        w.id = (0..).map(|n| format!("waiting-{now}-{n}")).find(|id| !self.waiting.iter().any(|w| &w.id == id)).unwrap_or_default();
        self.flash(format!("“{}” starts at {}, when your plan resets", first_line(&w.text), clock(w.at)), cx);
        self.waiting.push(w);
        self.save_tasks(cx);
        self.watch_waiting(window, cx);
        cx.notify();
    }

    /// Every 30 seconds while any task waits, start those that are due. The
    /// wall clock is checked each time, so a Mac that slept through the reset
    /// starts them when it wakes.
    pub(super) fn watch_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.waiting.is_empty() || self.waiting_watched {
            return;
        }
        self.waiting_watched = true;
        let bg = cx.background_executor().clone();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let more = this.update_in(cx, |this, window, cx| {
                    let now = qur_agents::now_secs();
                    let due: Vec<String> = this.waiting.iter().filter(|w| w.at <= now).map(|w| w.id.clone()).collect();
                    for id in due {
                        this.start_waiting(&id, window, cx);
                    }
                    this.waiting_watched = !this.waiting.is_empty();
                    this.waiting_watched
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
                bg.timer(Duration::from_secs(30)).await;
            }
        })
        .detach();
    }

    /// Start a waiting task now (on time, or its row's Start now).
    pub(super) fn start_waiting(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.waiting.iter().position(|w| w.id == id) else { return };
        let w = self.waiting.remove(i);
        self.save_tasks(cx);
        // An agent since removed from agents.toml: the first one, as restore_tasks does.
        let ix = self.roster.agents.iter().position(|a| a.id == w.agent).unwrap_or(0);
        self.start_task(ix, w.text, w.mentions, w.plan, window, cx);
        cx.notify();
    }

    pub(super) fn cancel_waiting(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(i) = self.waiting.iter().position(|w| w.id == id) else { return };
        let w = self.waiting.remove(i);
        self.save_tasks(cx);
        self.flash(format!("Cancelled “{}”", first_line(&w.text)), cx);
    }
}

/// "5:30pm", "4am": a local time as `/usage` writes it.
pub(super) fn clock(at: u64) -> String {
    let tm = local(at as libc::time_t);
    let h = match tm.tm_hour % 12 {
        0 => 12,
        h => h,
    };
    let ampm = if tm.tm_hour < 12 { "am" } else { "pm" };
    if tm.tm_min == 0 { format!("{h}{ampm}") } else { format!("{h}:{:02}{ampm}", tm.tm_min) }
}

fn local(t: libc::time_t) -> libc::tm {
    // SAFETY: localtime_r only writes the tm it's given.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm
}

/// When to start a task waiting on `/usage`'s session reset, in Unix
/// seconds: the reset plus `SLACK`. `now` picks the year (the text has none).
/// The zone in parentheses is the user's own, so the time is read as local.
/// shortcut: parses /usage's human text, which can change between Claude Code versions; switch to a JSON source if one appears.
pub(super) fn reset_at(text: &str, now: u64) -> Option<u64> {
    let (date, hour, min) = parse_reset(text)?;
    let n = local(now as libc::time_t);
    let mut tm = n;
    (tm.tm_hour, tm.tm_min, tm.tm_sec, tm.tm_isdst) = (hour as i32, min as i32, 0, -1);
    match date {
        Some((month, day)) => {
            let (month, day) = (month as i32 - 1, day as i32);
            // Days apart, roughly: a date well behind today is next year's
            // (Dec 31 → Jan 1); one far ahead is last year's, already past.
            let ahead = (month * 31 + day) - (n.tm_mon * 31 + n.tm_mday);
            tm.tm_year += if ahead < -7 { 1 } else if ahead > 300 { -1 } else { 0 };
            (tm.tm_mon, tm.tm_mday) = (month, day);
        }
        // Only a time: today's, or tomorrow's if that's gone by (mktime carries the day over).
        None if (hour as i32, min as i32) < (n.tm_hour, n.tm_min) => tm.tm_mday += 1,
        None => {}
    }
    // SAFETY: mktime reads and normalizes the tm it's given.
    let t = unsafe { libc::mktime(&mut tm) };
    (t >= 0).then(|| t as u64 + SLACK)
}

/// (month and day if given, hour 0–23, minute).
type Reset = (Option<(u32, u32)>, u32, u32);

/// "Current session: 9% used · resets Dec 6 at 5:30pm (Asia/Manila)" →
/// (Some((12, 6)), 17, 30). The date is optional ("resets 5:30pm").
fn parse_reset(text: &str) -> Option<Reset> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let line = text.lines().find_map(|l| l.trim().strip_prefix("Current session:"))?.to_lowercase();
    let r = line.split_once("resets ")?.1;
    let r = r.split('(').next()?.trim();
    let (date, time) = match r.split_once(" at ") {
        Some((d, t)) => (Some(d.trim()), t.trim()),
        None => (None, r),
    };
    let date = match date {
        Some(d) => {
            let (mon, day) = d.split_once(' ')?;
            let month = MONTHS.iter().position(|m| mon.get(..3) == Some(*m))? as u32 + 1;
            let day: u32 = day.trim().parse().ok().filter(|d| (1..=31).contains(d))?;
            Some((month, day))
        }
        None => None,
    };
    let (pm, hm) = match (time.strip_suffix("pm"), time.strip_suffix("am")) {
        (Some(t), _) => (true, t.trim()),
        (_, Some(t)) => (false, t.trim()),
        _ => return None,
    };
    let (h, m) = hm.split_once(':').unwrap_or((hm, "0"));
    let h: u32 = h.parse().ok().filter(|h| (1..=12).contains(h))?;
    let m: u32 = m.parse().ok().filter(|m| *m < 60)?;
    Some((date, h % 12 + if pm { 12 } else { 0 }, m))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(reset: &str) -> String {
        format!("Current session: 9% used · resets {reset} (Asia/Manila)\nCurrent week (all models): 17% used · resets Dec 7 at 4am (Asia/Manila)\n")
    }

    /// Local time → Unix seconds (as reset_at reads it).
    fn at(year: i32, month: i32, day: i32, hour: i32, min: i32) -> u64 {
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        (tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_isdst) = (year - 1900, month - 1, day, hour, min, -1);
        unsafe { libc::mktime(&mut tm) as u64 }
    }

    #[test]
    fn parses_times() {
        assert_eq!(parse_reset(&session("Dec 6 at 5:30pm")), Some((Some((12, 6)), 17, 30)));
        assert_eq!(parse_reset(&session("Dec 7 at 4am")), Some((Some((12, 7)), 4, 0)));
        // Midnight and noon.
        assert_eq!(parse_reset(&session("Jan 1 at 12am")), Some((Some((1, 1)), 0, 0)));
        assert_eq!(parse_reset(&session("Jan 1 at 12:15am")), Some((Some((1, 1)), 0, 15)));
        assert_eq!(parse_reset(&session("Jun 30 at 12pm")), Some((Some((6, 30)), 12, 0)));
        assert_eq!(parse_reset(&session("Jun 30 at 11:59pm")), Some((Some((6, 30)), 23, 59)));
        // No date, other spellings.
        assert_eq!(parse_reset(&session("5:30pm")), Some((None, 17, 30)));
        assert_eq!(parse_reset("Current session: 100% used · Resets Sept 3 at 9 PM"), Some((Some((9, 3)), 21, 0)));
    }

    #[test]
    fn refuses_what_it_cant_read() {
        for bad in ["Dec 6 at 5:30", "Dec 6 at 13pm", "Dec 6 at 0am", "Dec 6 at 5:60pm", "Dec 32 at 4am", "Foo 6 at 4am", "Dec at 4am", "soon", "Dec 6 at pm"] {
            assert_eq!(parse_reset(&session(bad)), None, "{bad}");
        }
        assert_eq!(parse_reset("Current session: 9% used"), None);
        assert_eq!(parse_reset("Current week (all models): 17% used · resets Dec 7 at 4am"), None);
        assert_eq!(parse_reset(""), None);
        assert_eq!(reset_at("API key, no plan", 0), None);
    }

    #[test]
    fn picks_the_next_occurrence() {
        let now = at(2026, 12, 6, 14, 0);
        assert_eq!(reset_at(&session("Dec 6 at 5:30pm"), now), Some(at(2026, 12, 6, 17, 30) + SLACK));
        assert_eq!(reset_at(&session("Dec 7 at 4am"), now), Some(at(2026, 12, 7, 4, 0) + SLACK));
        // Just gone by (a stale reading): today, so it starts right away.
        assert_eq!(reset_at(&session("Dec 6 at 1pm"), now), Some(at(2026, 12, 6, 13, 0) + SLACK));
        // Only a time: today, or tomorrow once it's past.
        assert_eq!(reset_at(&session("5:30pm"), now), Some(at(2026, 12, 6, 17, 30) + SLACK));
        assert_eq!(reset_at(&session("4am"), now), Some(at(2026, 12, 7, 4, 0) + SLACK));
    }

    #[test]
    fn rolls_over_the_year() {
        let eve = at(2026, 12, 31, 22, 0);
        assert_eq!(reset_at(&session("Jan 1 at 2am"), eve), Some(at(2027, 1, 1, 2, 0) + SLACK));
        assert_eq!(reset_at(&session("12am"), eve), Some(at(2027, 1, 1, 0, 0) + SLACK));
        // New Year's Day reading last night's reset: last year, not next December.
        let new_year = at(2027, 1, 1, 1, 0);
        assert_eq!(reset_at(&session("Dec 31 at 11pm"), new_year), Some(at(2026, 12, 31, 23, 0) + SLACK));
    }

    #[test]
    fn clock_reads_like_usage() {
        assert_eq!(clock(at(2026, 12, 6, 17, 30)), "5:30pm");
        assert_eq!(clock(at(2026, 12, 6, 4, 0)), "4am");
        assert_eq!(clock(at(2026, 12, 6, 0, 5)), "12:05am");
        assert_eq!(clock(at(2026, 12, 6, 12, 0)), "12pm");
    }
}
