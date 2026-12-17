//! Keep clipboard rows in memory and defer recycling shelf files until undo expires.
use crate::{clip, shelf};
use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

enum Change {
    Clips(Vec<(usize, clip::Item)>),
    Shelf(BTreeSet<u32>),
}

#[derive(Default)]
pub struct History(VecDeque<(Instant, Change)>);

impl History {
    pub fn pending(&self) -> bool {
        !self.0.is_empty()
    }

    pub fn copies(&mut self, rows: Vec<(usize, clip::Item)>) {
        if !rows.is_empty() {
            self.0.push_back((Instant::now(), Change::Clips(rows)));
        }
    }

    pub fn shelf(&mut self, ids: BTreeSet<u32>) {
        if !ids.is_empty() {
            self.0.push_back((Instant::now(), Change::Shelf(ids)));
        }
    }

    pub fn visible(&self, mut files: Vec<shelf::Item>) -> Vec<shelf::Item> {
        files.retain(|file| {
            !self
                .0
                .iter()
                .any(|(_, c)| matches!(c, Change::Shelf(ids) if ids.contains(&file.id)))
        });
        files
    }

    pub fn restore(&mut self, clips: &mut Vec<clip::Item>) {
        let Some((_, Change::Clips(items))) = self.0.pop_back() else {
            return;
        };
        let mut pins_changed = false;
        for (index, mut item) in items {
            if let Some(i) = clips.iter().position(|c| c.same(&item)) {
                if clips[i].pinned || !item.pinned {
                    continue;
                }
                clips.remove(i);
            }
            let pins = clips.iter().filter(|c| c.pinned).count();
            item.pinned &= pins < clip::MAX_PINS;
            pins_changed |= item.pinned;
            let at = if item.pinned {
                index.min(pins)
            } else {
                index.max(pins).min(clips.len())
            };
            clips.insert(at, item);
        }
        clips.truncate(clip::MAX_ITEMS);
        if pins_changed {
            clip::save_pins(clips);
        }
    }

    pub fn expire(&mut self) -> Option<usize> {
        if !self
            .0
            .front()
            .is_some_and(|(at, _)| at.elapsed() >= Duration::from_secs(5))
        {
            return None;
        }
        match self.0.pop_front()?.1 {
            Change::Clips(_) => Some(0),
            Change::Shelf(ids) => Some(shelf::remove_many(&ids)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undo_without_touching_disk() {
        let mut history = History::default();
        let mut clips = vec![clip::Item::text("b".into())];
        history.copies(vec![(0, clip::Item::text("a".into()))]);
        let files = shelf::demo_items();
        history.shelf([files[0].id].into_iter().collect());
        assert_eq!(history.visible(files.clone()).len(), files.len() - 1);
        history.restore(&mut clips);
        assert_eq!(history.visible(files.clone()).len(), files.len());
        history.restore(&mut clips);
        assert_eq!(clips[0].text, "a");
        assert!(!history.pending());
    }
}
