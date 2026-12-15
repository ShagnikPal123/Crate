//! What plays and in which order. The website's queue.js follows the same rules.
//!
//! The list you started (an album, playlist, mix...) plays in `list` order. The priority queue goes
//! first. When the list runs out it repeats, or songs picked by the player follow it.

use rand::seq::SliceRandom;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

/// Which part of the stack an upcoming song belongs to.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// The priority queue.
    First,
    List,
    /// Added to keep the music going.
    More,
    /// The list, the next time around.
    Again,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// Right after this song.
    Top,
    /// The end of the priority queue.
    First,
    /// After the rest of the list.
    End,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Queue {
    /// The list as shown, e.g. in album order.
    pub context: Vec<i64>,
    pub context_name: String,
    /// The same songs as played, then the ones added to keep going (the last `more`).
    #[serde(default)]
    list: Vec<i64>,
    /// Where the list is.
    #[serde(default)]
    at: usize,
    #[serde(default)]
    more: usize,
    /// The order of the next time around. Filled ahead of time, so what is shown is what plays.
    #[serde(default)]
    again: Vec<i64>,
    /// The priority queue.
    pub user: VecDeque<i64>,
    /// What you heard, newest last.
    #[serde(default)]
    past: Vec<i64>,
    pub current: Option<i64>,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// With `Repeat::One`: how many more times, `None` for endlessly.
    #[serde(default)]
    pub left: Option<u32>,
    /// The mode to go back to after that.
    #[serde(default)]
    before: Repeat,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Upcoming {
    pub id: i64,
    pub part: Part,
}

/// Where a place in the stack really is.
enum Slot {
    User(usize),
    List(usize),
    Again(usize),
}

impl Queue {
    /// Any order is equally likely, except that the last 3 songs you heard wait until the second half.
    fn mixed(&self, ids: &[i64]) -> Vec<i64> {
        let mut rng = rand::thread_rng();
        let recent: HashSet<i64> = self.current.iter().chain(self.past.iter().rev()).take(3).copied().collect();
        let (mut wait, mut out): (Vec<i64>, Vec<i64>) = ids.iter().partition(|id| recent.contains(id));
        out.shuffle(&mut rng);
        wait.shuffle(&mut rng);
        let half = out.len().div_ceil(2);
        for id in wait {
            out.insert(rng.gen_range(half..=out.len()), id);
        }
        if out.len() > 1 && out.first().copied() == self.current {
            out.rotate_left(1);
        }
        out
    }

    fn set_current(&mut self, id: i64) {
        if let Some(old) = self.current.filter(|old| *old != id) {
            self.past.push(old);
            if self.past.len() > 100 {
                self.past.remove(0);
            }
        }
        self.current = Some(id);
    }

    /// Keeps the next time around ready while the whole list repeats.
    fn prepare(&mut self) {
        if self.repeat == Repeat::All && self.again.is_empty() {
            self.again = if self.shuffle { self.mixed(&self.context) } else { self.context.clone() };
        }
    }

    pub fn set_context(&mut self, ids: Vec<i64>, start: usize, name: String) {
        let Some(&first) = ids.get(start.min(ids.len().saturating_sub(1))) else { return };
        let start = start.min(ids.len() - 1);
        self.set_current(first);
        if self.shuffle {
            let rest: Vec<i64> = ids.iter().enumerate().filter(|(i, _)| *i != start).map(|(_, id)| *id).collect();
            self.list = std::iter::once(first).chain(self.mixed(&rest)).collect();
            self.at = 0;
        } else {
            self.list = ids.clone();
            self.at = start;
        }
        self.context = ids;
        self.context_name = name;
        self.more = 0;
        self.again.clear();
        self.prepare();
    }

    /// After loading a saved session. Older versions of Crate stored the order differently.
    pub fn repair(&mut self) {
        if self.list.is_empty() && !self.context.is_empty() {
            self.list = self.context.clone();
            self.at = self.current.and_then(|c| self.list.iter().position(|x| *x == c)).unwrap_or(0);
            if self.shuffle {
                self.shuffle = false;
                self.set_shuffle(true);
            }
        }
        self.at = self.at.min(self.list.len().saturating_sub(1));
        self.more = self.more.min(self.rest());
        self.prepare();
    }

    /// How many songs of the list are still to come.
    fn rest(&self) -> usize {
        self.list.len().saturating_sub(self.at + 1)
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if self.shuffle == on {
            return;
        }
        self.shuffle = on;
        let now = self.list.get(self.at).copied();
        self.more = 0;
        self.again.clear();
        if on {
            let mut rest = self.context.clone();
            if let Some(i) = now.and_then(|n| rest.iter().position(|x| *x == n)) {
                rest.remove(i);
            }
            self.list = now.into_iter().chain(self.mixed(&rest)).collect();
            self.at = 0;
        } else {
            self.list = self.context.clone();
            self.at = now.and_then(|n| self.list.iter().position(|x| *x == n)).unwrap_or(0);
        }
        self.prepare();
    }

    /// `left`: how many more times this song plays, `None` for endlessly. Only for `Repeat::One`.
    pub fn set_repeat(&mut self, mode: Repeat, left: Option<u32>) {
        if self.repeat != Repeat::One {
            self.before = self.repeat;
        }
        self.repeat = mode;
        self.left = if mode == Repeat::One { left } else { None };
        if mode == Repeat::All {
            let extra = self.more.min(self.rest());
            self.list.truncate(self.list.len() - extra);
            self.more = 0;
        }
        self.prepare();
    }

    fn end_count(&mut self) {
        self.repeat = self.before;
        self.left = None;
        self.prepare();
    }

    /// What plays after the current song finishes on its own.
    pub fn peek_next(&self) -> Option<i64> {
        if self.repeat == Repeat::One && self.left != Some(0) {
            return self.current;
        }
        self.user.front().or(self.list.get(self.at + 1)).or(self.again.first()).copied()
    }

    /// Moves to the next song. `manual` = you pressed Next, so repeating this song does not apply.
    pub fn advance(&mut self, manual: bool) -> Option<i64> {
        if self.repeat == Repeat::One {
            match self.left {
                None if !manual => return self.current,
                Some(n) if !manual && n > 0 => {
                    self.left = Some(n - 1);
                    if n == 1 {
                        self.end_count();
                    }
                    return self.current;
                }
                None => {}
                Some(_) => self.end_count(),
            }
        }
        let id = if let Some(id) = self.user.pop_front() {
            id
        } else if self.at + 1 < self.list.len() {
            self.at += 1;
            self.list[self.at]
        } else if !self.context.is_empty() && (manual || self.repeat == Repeat::All) {
            self.start_again()?
        } else {
            return None;
        };
        self.set_current(id);
        self.current
    }

    fn start_again(&mut self) -> Option<i64> {
        self.list = if !self.again.is_empty() {
            std::mem::take(&mut self.again)
        } else if self.shuffle {
            self.mixed(&self.context)
        } else {
            self.context.clone()
        };
        self.more = 0;
        self.at = 0;
        self.prepare();
        self.list.first().copied()
    }

    /// The song you heard last, also when shuffled. Next then brings you back to this one.
    pub fn previous(&mut self) -> Option<i64> {
        let Some(last) = self.past.pop() else { return self.current };
        if self.at > 0 && self.current == self.list.get(self.at).copied() && self.list[self.at - 1] == last {
            self.at -= 1;
        } else if let Some(now) = self.current {
            self.user.push_front(now);
        }
        self.current = Some(last);
        self.current
    }

    /// Called when playback reaches song `id` by itself (gapless hand-over).
    pub fn on_started(&mut self, id: i64) {
        if self.peek_next() == Some(id) {
            self.advance(false);
            return;
        }
        if let Some(i) = self.user.iter().position(|x| *x == id) {
            self.user.remove(i);
        } else if let Some(i) = (self.at..self.list.len()).chain(0..self.at).find(|i| self.list[*i] == id) {
            self.at = i;
        }
        self.set_current(id);
    }

    // ---------- the stack you see ----------

    pub fn upcoming(&self, limit: usize) -> Vec<Upcoming> {
        let own = self.list.len() - self.more;
        let list = self.list.iter().enumerate().skip(self.at + 1);
        self.user
            .iter()
            .map(|&id| Upcoming { id, part: Part::First })
            .chain(list.map(|(i, &id)| Upcoming { id, part: if i < own { Part::List } else { Part::More } }))
            .chain(self.again.iter().filter(|_| self.repeat == Repeat::All).map(|&id| Upcoming { id, part: Part::Again }))
            .take(limit)
            .collect()
    }

    fn slot(&self, n: usize) -> Option<Slot> {
        let (user, rest) = (self.user.len(), self.rest());
        if n < user {
            Some(Slot::User(n))
        } else if n < user + rest {
            Some(Slot::List(self.at + 1 + n - user))
        } else if n - user - rest < self.again.len() {
            Some(Slot::Again(n - user - rest))
        } else {
            None
        }
    }

    /// Takes song `n` out of the stack.
    pub fn remove_upcoming(&mut self, n: usize) -> Option<i64> {
        match self.slot(n)? {
            Slot::User(i) => self.user.remove(i),
            Slot::Again(i) => Some(self.again.remove(i)),
            Slot::List(i) => {
                if i >= self.list.len() - self.more {
                    self.more -= 1;
                }
                Some(self.list.remove(i))
            }
        }
    }

    /// Moves a song up or down the stack. Dropping it among the priority songs makes it one of them.
    pub fn shift(&mut self, from: usize, to: usize) {
        if from == to {
            return;
        }
        let was_first = from < self.user.len();
        let Some(id) = self.remove_upcoming(from) else { return };
        let user = self.user.len();
        // On the line between the two, it stays on the side it came from.
        if to < user || (to == user && was_first) {
            self.user.insert(to.min(user), id);
        } else if to - user <= self.rest() {
            let i = (self.at + 1 + to - user).min(self.list.len());
            if i > self.list.len() - self.more {
                self.more += 1;
            }
            self.list.insert(i, id);
        } else {
            let i = (to - user - self.rest()).min(self.again.len());
            self.again.insert(i, id);
        }
    }

    /// Moves song `n` into the priority queue: to its end or, with `top`, right after this song.
    pub fn prioritize(&mut self, n: usize, top: bool) {
        if let Some(id) = self.remove_upcoming(n) {
            self.enqueue(&[id], if top { Place::Top } else { Place::First });
        }
    }

    pub fn enqueue(&mut self, ids: &[i64], place: Place) {
        match place {
            Place::Top => ids.iter().rev().for_each(|id| self.user.push_front(*id)),
            Place::First => self.user.extend(ids.iter().copied()),
            Place::End => {
                let i = self.list.len() - self.more;
                self.list.splice(i..i, ids.iter().copied());
            }
        }
    }

    /// Jumps to song `n` of `upcoming()`. Returns the song to play.
    pub fn jump(&mut self, n: usize) -> Option<i64> {
        let id = match self.slot(n)? {
            Slot::User(i) => {
                self.user.drain(..i);
                self.user.pop_front()?
            }
            Slot::List(i) => {
                self.at = i;
                self.list[i]
            }
            Slot::Again(i) => {
                self.start_again();
                self.at = i;
                *self.list.get(i)?
            }
        };
        self.set_current(id);
        self.current
    }

    /// The songs that could use company: how many are left when nothing repeats.
    pub fn running_out(&self) -> bool {
        self.repeat == Repeat::Off && self.current.is_some() && self.rest() < 3
    }

    /// Songs the player should not pick again right away.
    pub fn around(&self) -> HashSet<i64> {
        let from = self.at.saturating_sub(12);
        self.list.iter().skip(from).chain(&self.user).chain(self.past.iter().rev().take(12)).chain(&self.current).copied().collect()
    }

    pub fn keep_going(&mut self, ids: &[i64]) {
        self.list.extend(ids);
        self.more += ids.len();
    }

    /// Drops the songs that were added to keep going.
    pub fn stop_going(&mut self) {
        let extra = self.more.min(self.rest());
        self.list.truncate(self.list.len() - extra);
        self.more = 0;
    }

    /// Takes deleted songs out everywhere. Returns true if the current one is among them.
    pub fn forget(&mut self, gone: &HashSet<i64>) -> bool {
        let own = self.list.len() - self.more;
        let before = self.list.iter().take(self.at).filter(|id| gone.contains(id)).count();
        let here = self.list.get(self.at).copied();
        let extra = self.list.iter().skip(own).filter(|id| gone.contains(id)).count();
        self.at -= before;
        self.more -= extra;
        // The place in the list stays, even if its own song is deleted.
        let mut i = 0;
        let at = self.at + before;
        self.list.retain(|id| {
            i += 1;
            i - 1 == at || !gone.contains(id)
        });
        if here.is_some_and(|h| gone.contains(&h)) && at >= own {
            self.more += 1;
        }
        self.user.retain(|id| !gone.contains(id));
        for list in [&mut self.context, &mut self.again, &mut self.past] {
            list.retain(|id| !gone.contains(id));
        }
        self.prepare();
        self.current.is_some_and(|c| gone.contains(&c))
    }

    /// Goes back to the first song of the list (after it ran out).
    pub fn restart(&mut self) -> Option<i64> {
        let id = self.start_again()?;
        self.set_current(id);
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(ids: &[i64], start: usize) -> Queue {
        let mut q = Queue::default();
        q.set_context(ids.to_vec(), start, "test".into());
        q
    }
    fn ids(q: &Queue) -> Vec<i64> {
        q.upcoming(100).iter().map(|u| u.id).collect()
    }

    #[test]
    fn next_and_previous() {
        let mut q = q(&[10, 20, 30], 0);
        assert_eq!(q.current, Some(10));
        assert_eq!(q.peek_next(), Some(20));
        assert_eq!(q.advance(true), Some(20));
        assert_eq!(q.advance(true), Some(30));
        assert_eq!(q.advance(false), None);
        assert_eq!(q.previous(), Some(20));
        assert_eq!(q.advance(true), Some(30));
    }

    #[test]
    fn repeat_all_really_repeats_and_shows_it() {
        let mut q = q(&[1, 2, 3], 1);
        assert_eq!(ids(&q), [3]);
        q.set_repeat(Repeat::All, None);
        assert_eq!(ids(&q), [3, 1, 2, 3]);
        assert_eq!(q.upcoming(9)[1].part, Part::Again);
        q.shuffle = true;
        for _ in 0..40 {
            let plan = q.peek_next();
            assert!(plan.is_some());
            q.on_started(plan.unwrap());
            assert_eq!(q.current, plan);
        }
    }

    #[test]
    fn a_song_repeats_a_set_number_of_times() {
        let mut q = q(&[1, 2], 0);
        q.set_repeat(Repeat::All, None);
        q.set_repeat(Repeat::One, Some(2));
        q.on_started(1);
        assert_eq!((q.repeat, q.left), (Repeat::One, Some(1)));
        q.on_started(1);
        assert_eq!((q.repeat, q.left, q.current), (Repeat::All, None, Some(1)));
        assert_eq!(q.peek_next(), Some(2));
        q.set_repeat(Repeat::One, None);
        assert_eq!(q.advance(false), Some(1));
        assert_eq!(q.advance(true), Some(2));
    }

    #[test]
    fn priority_songs_play_in_the_order_added_then_the_list_goes_on() {
        let mut q = q(&[1, 2, 3], 0);
        q.enqueue(&[99], Place::First);
        q.enqueue(&[98], Place::First);
        q.enqueue(&[77], Place::Top);
        q.enqueue(&[50], Place::End);
        assert_eq!(ids(&q), [77, 99, 98, 2, 3, 50]);
        assert_eq!(q.advance(false), Some(77));
        q.on_started(99);
        assert_eq!(q.advance(false), Some(98));
        assert_eq!(q.advance(false), Some(2));
    }

    #[test]
    fn songs_move_up_and_down_the_stack() {
        let mut q = q(&[1, 2, 3, 4], 0);
        q.enqueue(&[8, 9], Place::First);
        q.shift(4, 2); // 4 goes before 2, still in the list
        assert_eq!(ids(&q), [8, 9, 4, 2, 3]);
        assert_eq!(q.user.len(), 2);
        q.shift(3, 0); // 2 becomes the first priority song
        assert_eq!(ids(&q), [2, 8, 9, 4, 3]);
        assert_eq!(q.user.len(), 3);
        q.shift(0, 4);
        assert_eq!(ids(&q), [8, 9, 4, 3, 2]);
        q.prioritize(4, false);
        assert_eq!(ids(&q), [8, 9, 2, 4, 3]);
        q.remove_upcoming(3);
        assert_eq!(ids(&q), [8, 9, 2, 3]);
        assert_eq!(q.jump(3), Some(3));
        assert_eq!(q.user.len(), 3, "priority songs wait when you jump past them");
    }

    #[test]
    fn back_never_jumps_to_a_random_song_when_shuffled() {
        let mut q = Queue { shuffle: true, ..Default::default() };
        q.set_context((1..=20).collect(), 4, String::new());
        q.set_repeat(Repeat::All, None);
        assert_eq!(q.previous(), Some(5));
        let second = q.advance(true);
        q.advance(true);
        assert_eq!(q.previous(), second);
        assert_eq!(q.previous(), Some(5));
    }

    #[test]
    fn shuffle_plays_every_song_once_and_keeps_the_last_three_away() {
        let all: Vec<i64> = (0..30).collect();
        let mut starts = HashSet::new();
        for _ in 0..300 {
            let mut q = q(&all, 7);
            q.past = vec![1, 2];
            q.set_shuffle(true);
            assert_eq!(q.current, Some(7));
            let order = ids(&q);
            assert!(!order[..10].contains(&1) && !order[..10].contains(&2));
            starts.insert(order[0]);
            let mut seen: Vec<i64> = order.into_iter().chain([7]).collect();
            seen.sort();
            assert_eq!(seen, all);
        }
        assert!(starts.len() > 20, "any other song can come first");
    }

    #[test]
    fn extra_songs_follow_and_deleted_songs_leave() {
        let mut q = q(&[1, 2, 3], 1);
        assert!(q.running_out());
        q.keep_going(&[10, 11]);
        assert_eq!(q.upcoming(9).iter().map(|u| u.part).collect::<Vec<_>>(), [Part::List, Part::More, Part::More]);
        q.enqueue(&[5], Place::End);
        assert_eq!(ids(&q), [3, 5, 10, 11]);
        assert!(!q.forget(&HashSet::from([1, 10])));
        assert_eq!((q.current, ids(&q)), (Some(2), vec![3, 5, 11]));
        assert!(q.forget(&HashSet::from([2])));
        assert_eq!(q.advance(true), Some(3));
        q.set_repeat(Repeat::All, None);
        assert_eq!(ids(&q), [5, 3]);
    }

    #[test]
    fn reads_sessions_saved_by_older_versions() {
        let old = r#"{"context":[4,5,6],"context_name":"x","order":[0,1,2],"pos":1,"user":[],"current":5,"shuffle":false,"repeat":"all"}"#;
        let mut q: Queue = serde_json::from_str(old).unwrap();
        q.repair();
        assert_eq!(ids(&q), [6, 4, 5, 6]);
    }
}
