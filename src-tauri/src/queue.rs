//! Play queue: a "context" (album, playlist, mix...) plus a user "Next up" queue that plays first.

use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Queue {
    pub context: Vec<i64>,
    pub context_name: String,
    /// Play order: indices into `context`.
    order: Vec<usize>,
    /// Position in `order` of the context track (last played from context).
    pos: usize,
    pub user: VecDeque<i64>,
    pub current: Option<i64>,
    pub shuffle: bool,
    pub repeat: Repeat,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Upcoming {
    pub id: i64,
    pub from_user: bool,
}

impl Queue {
    pub fn set_context(&mut self, ids: Vec<i64>, start: usize, name: String) {
        let start = start.min(ids.len().saturating_sub(1));
        self.context = ids;
        self.context_name = name;
        self.rebuild_order(Some(start));
        self.current = self.context.get(start).copied();
    }

    fn rebuild_order(&mut self, keep_first: Option<usize>) {
        let n = self.context.len();
        if self.shuffle {
            let mut rest: Vec<usize> = (0..n).filter(|i| Some(*i) != keep_first).collect();
            rest.shuffle(&mut rand::thread_rng());
            self.order = keep_first.into_iter().filter(|i| *i < n).chain(rest).collect();
            self.pos = 0;
        } else {
            self.order = (0..n).collect();
            self.pos = keep_first.unwrap_or(0).min(n.saturating_sub(1));
        }
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if self.shuffle == on {
            return;
        }
        self.shuffle = on;
        let cur_ctx = self.order.get(self.pos).copied();
        self.rebuild_order(cur_ctx);
    }

    fn next_context_pos(&self, manual: bool) -> Option<usize> {
        if self.order.is_empty() {
            return None;
        }
        if self.pos + 1 < self.order.len() {
            Some(self.pos + 1)
        } else if self.repeat == Repeat::All || (manual && self.repeat == Repeat::One) {
            Some(0)
        } else {
            None
        }
    }

    /// What plays after the current track finishes on its own.
    pub fn peek_next(&self) -> Option<i64> {
        if self.repeat == Repeat::One {
            return self.current;
        }
        if let Some(id) = self.user.front() {
            return Some(*id);
        }
        self.next_context_pos(false).map(|p| self.context[self.order[p]])
    }

    /// Moves to the next track. `manual` = user pressed Next (ignores repeat-one).
    pub fn advance(&mut self, manual: bool) -> Option<i64> {
        if !manual && self.repeat == Repeat::One {
            return self.current;
        }
        if let Some(id) = self.user.pop_front() {
            self.current = Some(id);
            return self.current;
        }
        match self.next_context_pos(manual) {
            Some(p) => {
                if p == 0 && self.shuffle && self.order.len() > 1 {
                    self.rebuild_order(None);
                }
                self.pos = p.min(self.order.len() - 1);
                self.current = Some(self.context[self.order[self.pos]]);
                self.current
            }
            None => None,
        }
    }

    pub fn previous(&mut self) -> Option<i64> {
        if self.order.is_empty() {
            return self.current;
        }
        if self.pos > 0 {
            self.pos -= 1;
        } else if self.repeat == Repeat::All && !self.shuffle {
            // Shuffled, the end of the list would be a random song you have not heard yet.
            self.pos = self.order.len() - 1;
        }
        self.current = Some(self.context[self.order[self.pos]]);
        self.current
    }

    /// Called when playback actually reaches track `id` (gapless hand-over).
    pub fn on_started(&mut self, id: i64) {
        if self.current == Some(id) && self.repeat == Repeat::One {
            return;
        }
        if self.peek_next() == Some(id) {
            self.advance(false);
            return;
        }
        if let Some(i) = self.user.iter().position(|x| *x == id) {
            self.user.remove(i);
            self.current = Some(id);
            return;
        }
        if let Some(p) = self.order.iter().position(|&ci| self.context[ci] == id) {
            self.pos = p;
        }
        self.current = Some(id);
    }

    pub fn add(&mut self, ids: &[i64]) {
        self.user.extend(ids.iter().copied());
    }

    pub fn play_next(&mut self, ids: &[i64]) {
        for id in ids.iter().rev() {
            self.user.push_front(*id);
        }
    }

    pub fn upcoming(&self, limit: usize) -> Vec<Upcoming> {
        let mut out: Vec<Upcoming> =
            self.user.iter().map(|&id| Upcoming { id, from_user: true }).collect();
        let mut p = self.pos;
        let mut guard = 0;
        while out.len() < limit && guard < self.order.len() {
            guard += 1;
            p += 1;
            if p >= self.order.len() {
                if self.repeat == Repeat::All {
                    p = 0;
                } else {
                    break;
                }
            }
            out.push(Upcoming { id: self.context[self.order[p]], from_user: false });
        }
        out.truncate(limit);
        out
    }

    /// Jumps to item `index` of `upcoming()`. Returns the track to play.
    pub fn jump(&mut self, index: usize) -> Option<i64> {
        if index < self.user.len() {
            let id = self.user.remove(index)?;
            self.user.drain(..index);
            self.current = Some(id);
            return self.current;
        }
        let steps = index - self.user.len() + 1;
        self.user.clear();
        if self.order.is_empty() {
            return None;
        }
        let n = self.order.len();
        self.pos = (self.pos + steps) % n;
        self.current = Some(self.context[self.order[self.pos]]);
        self.current
    }

    /// Removes item `index` of `upcoming()`.
    pub fn remove_upcoming(&mut self, index: usize) {
        if index < self.user.len() {
            self.user.remove(index);
            return;
        }
        let n = self.order.len();
        if n == 0 {
            return;
        }
        let target = (self.pos + index - self.user.len() + 1) % n;
        if target == self.pos {
            return;
        }
        self.order.remove(target);
        if target < self.pos {
            self.pos -= 1;
        }
    }

    /// Goes back to the first track of the context (after the queue ran out).
    pub fn restart(&mut self) -> Option<i64> {
        if self.order.is_empty() {
            return None;
        }
        if self.shuffle {
            self.rebuild_order(None);
        }
        self.pos = 0;
        self.current = Some(self.context[self.order[0]]);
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

    #[test]
    fn next_and_previous() {
        let mut q = q(&[10, 20, 30], 0);
        assert_eq!(q.current, Some(10));
        assert_eq!(q.peek_next(), Some(20));
        assert_eq!(q.advance(true), Some(20));
        assert_eq!(q.advance(true), Some(30));
        assert_eq!(q.advance(false), None);
        assert_eq!(q.previous(), Some(20));
    }

    #[test]
    fn repeat_all_wraps_and_repeat_one_holds() {
        let mut q = q(&[1, 2], 1);
        q.repeat = Repeat::All;
        assert_eq!(q.peek_next(), Some(1));
        q.repeat = Repeat::One;
        assert_eq!(q.peek_next(), Some(2));
        assert_eq!(q.advance(false), Some(2));
        assert_eq!(q.advance(true), Some(1));
    }

    #[test]
    fn user_queue_plays_first_then_context_resumes() {
        let mut q = q(&[1, 2, 3], 0);
        q.add(&[99]);
        q.play_next(&[77]);
        let up: Vec<i64> = q.upcoming(10).iter().map(|u| u.id).collect();
        assert_eq!(up, vec![77, 99, 2, 3]);
        assert_eq!(q.advance(false), Some(77));
        q.on_started(99);
        assert_eq!(q.current, Some(99));
        assert_eq!(q.advance(false), Some(2));
    }

    #[test]
    fn back_never_jumps_to_a_random_song_when_shuffled() {
        let mut q = Queue::default();
        q.shuffle = true;
        q.repeat = Repeat::All;
        q.set_context((1..=20).collect(), 4, String::new());
        assert_eq!(q.previous(), Some(5));
        let second = q.advance(true);
        q.advance(true);
        assert_eq!(q.previous(), second);
        assert_eq!(q.previous(), Some(5));
    }

    #[test]
    fn shuffle_keeps_current_first_and_all_tracks() {
        let ids: Vec<i64> = (0..50).collect();
        let mut q = q(&ids, 7);
        q.set_shuffle(true);
        assert_eq!(q.current, Some(7));
        let mut seen = vec![7];
        while let Some(id) = q.advance(false) {
            seen.push(id);
        }
        seen.sort();
        assert_eq!(seen, ids);
    }

    #[test]
    fn jump_and_remove() {
        let mut q = q(&[1, 2, 3, 4], 0);
        q.add(&[9]);
        q.remove_upcoming(1); // removes 2
        let up: Vec<i64> = q.upcoming(10).iter().map(|u| u.id).collect();
        assert_eq!(up, vec![9, 3, 4]);
        assert_eq!(q.jump(2), Some(4));
        assert!(q.user.is_empty());
    }
}
