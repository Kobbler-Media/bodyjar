//! Dropping closed scopes. The collector decides which are unused; their classes, class
//! files and names go, and every thread drops what it cached of them.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};

use super::Machine;
use super::Shared;
use crate::mem::Group;
use crate::resolve::ScopeId;

impl Shared {
    /// A new machine's record of the epoch its caches are as new as.
    pub(super) fn follow(&mut self, epoch: &AtomicU64) -> Arc<AtomicU64> {
        let seen = Arc::new(AtomicU64::new(epoch.load(Ordering::Acquire)));
        self.followers.retain(|f| f.strong_count() > 0);
        self.followers.push(Arc::downgrade(&seen));
        seen
    }

    /// A class id nothing uses any more: its class is gone and so is every cache made
    /// while it was there.
    pub(super) fn reusable_id(&mut self) -> Option<u32> {
        let &(epoch, id) = self.free_ids.front()?;
        let behind = |f: &Weak<AtomicU64>| f.upgrade().is_some_and(|seen| seen.load(Ordering::Acquire) < epoch);
        if self.followers.iter().any(behind) {
            return None;
        }
        self.free_ids.pop_front();
        Some(id)
    }
}

impl Machine {
    /// Forget `scope` and the scopes below it: the first collection that finds no object of
    /// their classes reachable and none of their code running frees them, and one is due at
    /// once. May be called again to have that checked soon.
    pub fn close_scope(&mut self, scope: ScopeId) {
        let mut s = self.shared.lock().unwrap();
        let mut closing = vec![scope];
        while let Some(scope) = closing.pop() {
            if let Some(known) = s.scopes.get_mut(&scope) {
                known.closed = true;
            }
            closing.extend(s.scope_parents.iter().filter(|(_, p)| **p == scope && scope != ScopeId::ROOT).map(|(c, _)| *c));
        }
        drop(s);
        self.mem.want_collection();
    }

    /// The scopes this thread is running code of, the root aside.
    pub(super) fn running_scopes(&self) -> Vec<ScopeId> {
        let checked = self.frames.iter().map(|f| f.owner.scope).chain(self.held_scopes.iter().copied());
        let mut scopes: Vec<ScopeId> = checked.chain(self.fast.scopes()).filter(|&s| s != ScopeId::ROOT).collect();
        scopes.sort_unstable_by_key(|s| s.0);
        scopes.dedup();
        scopes
    }

    /// The closed scopes, with what the collector needs to decide about them.
    pub(super) fn closed_scopes(&self) -> (Vec<ScopeId>, Vec<Group>) {
        let mut running: HashSet<ScopeId> = self.running_scopes().into_iter().collect();
        let s = self.shared.lock().unwrap();
        let closed: Vec<ScopeId> = s.scopes.iter().filter(|(_, x)| x.closed).map(|(&id, _)| id).collect();
        if closed.is_empty() {
            return Default::default();
        }
        running.extend(s.published_scopes.values().flatten());
        let index = |scope: &ScopeId| closed.iter().position(|c| c == scope);
        let mut groups: Vec<Group> = closed
            .iter()
            .map(|scope| Group {
                classes: HashSet::new(),
                tokens: s.scopes[scope].loader.into_iter().collect(),
                roots: Vec::new(),
                parent: s.scope_parents.get(scope).and_then(index),
                live: running.contains(scope),
            })
            .collect();
        for (id, i) in s.class_id_scopes.iter().zip(1..).filter_map(|(scope, id)| Some((id, index(scope)?))) {
            groups[i].classes.insert(id);
        }
        for ((scope, _), &obj) in &s.class_objs {
            index(scope).into_iter().for_each(|i| groups[i].tokens.push(obj));
        }
        for entry in s.classes.values().flatten().filter(|(scope, e)| **scope == e.scope).map(|(_, e)| e) {
            index(&entry.scope).into_iter().for_each(|i| groups[i].roots.extend(entry.statics.refs()));
        }
        // An open scope needs its parent.
        for (_, parent) in s.scope_parents.iter().filter(|(id, _)| index(id).is_none()) {
            index(parent).into_iter().for_each(|i| groups[i].live = true);
        }
        (closed, groups)
    }

    pub(super) fn unload(&mut self, gone: HashSet<ScopeId>) {
        if gone.is_empty() {
            return;
        }
        let mut dropped = Vec::new();
        {
            let mut guard = self.shared.lock().unwrap();
            let s = &mut *guard;
            for by_scope in s.classes.values_mut() {
                dropped.extend(gone.iter().filter_map(|scope| by_scope.remove(scope)));
            }
            s.classes.retain(|_, by_scope| !by_scope.is_empty());
            for by_scope in s.class_ids.values_mut() {
                by_scope.retain(|scope, _| !gone.contains(scope));
            }
            s.class_ids.retain(|_, by_scope| !by_scope.is_empty());
            // Under the lock, so that a machine registering now starts out up to date.
            let epoch = self.code_epoch.fetch_add(1, Ordering::Release) + 1;
            for (i, name) in s.class_id_names.iter_mut().enumerate() {
                if !name.is_empty() && gone.contains(&s.class_id_scopes[i]) {
                    *name = String::new();
                    s.free_ids.push_back((epoch, i as u32 + 1));
                }
            }
            s.class_objs.retain(|(scope, _), _| !gone.contains(scope));
            s.class_obj_names.retain(|_, (scope, _)| !gone.contains(scope));
            s.scope_parents.retain(|scope, _| !gone.contains(scope));
            s.scopes.retain(|scope, _| !gone.contains(scope));
            s.finalizable_dirty = true;
        }
        drop(dropped);
        // Waiting threads hold caches too.
        self.thread_table().unpark_waiting();
    }

    /// This thread has dropped everything it cached before `epoch`.
    pub(crate) fn caught_up(&self, epoch: u64) {
        self.seen_epoch.store(epoch, Ordering::Release);
    }

    /// The scopes that still exist, the root aside.
    pub(crate) fn existing_scopes(&self) -> HashSet<ScopeId> {
        self.shared.lock().unwrap().scope_parents.keys().copied().collect()
    }
}
