//! Class-loading scopes: who defines a class, and in which order that is found out.

use std::collections::HashMap;
use std::sync::Arc;

use super::{Machine, CLASS_DEPTH_CAP, SCOPE_CHAIN_CAP};
use crate::error::{JavaFault, VmError};
use crate::mem::JRef;
use crate::resolve::{load_and_link_bytes, ClassEntry, ScopeId};

/// Finds the class file of an internal name, or defines the class itself
/// ([`Machine::define_class_in`]). May run Java and load other classes.
pub type ClassFinder = Arc<dyn Fn(&mut Machine, &str) -> Result<Option<Vec<u8>>, JavaFault> + Send + Sync>;

#[derive(Default)]
pub(super) struct Scope {
    /// Class files by internal name.
    pub(super) source: HashMap<String, Vec<u8>>,
    pub(super) finder: Option<ClassFinder>,
    /// The `ClassLoader` standing for the scope. Lives as long as the scope.
    pub(super) loader: Option<JRef>,
    /// Goes as soon as nothing refers to its classes.
    pub(super) closed: bool,
}

impl Machine {
    pub fn open_scope(&mut self, parent: ScopeId) -> ScopeId {
        let mut s = self.shared.lock().unwrap();
        s.next_scope = s.next_scope.wrapping_add(1);
        let id = ScopeId(s.next_scope);
        s.scope_parents.insert(id, parent);
        s.scopes.insert(id, Scope::default());
        id
    }

    /// The parent of `scope`; `None` for the root and for a scope that is gone.
    pub fn scope_parent(&self, scope: ScopeId) -> Option<ScopeId> {
        self.shared.lock().unwrap().scope_parents.get(&scope).copied()
    }

    /// Add class files to a scope. A later one replaces an earlier one of the same name.
    pub fn add_host_classes_in<N: Into<String>>(
        &mut self,
        scope: ScopeId,
        classes: impl IntoIterator<Item = (N, Vec<u8>)>,
    ) {
        if scope == ScopeId::ROOT {
            // The root's list keeps names for good.
            let classes = classes.into_iter().map(|(n, b)| (&*Box::leak(n.into().into_boxed_str()), b));
            return self.add_host_classes(classes);
        }
        if let Some(known) = self.shared.lock().unwrap().scopes.get_mut(&scope) {
            known.source.extend(classes.into_iter().map(|(n, b)| (n.into(), b)));
        }
    }

    /// Let `loader`, a `java.lang.ClassLoader`, stand for `scope`: from now on the scope
    /// lives as long as the loader, an object of one of its classes or code of it does.
    pub fn set_scope_loader(&mut self, scope: ScopeId, loader: JRef) {
        if let Some(known) = self.shared.lock().unwrap().scopes.get_mut(&scope) {
            known.loader = Some(loader);
            known.closed = true;
        }
    }

    /// Ask `finder` for the classes neither the parents of `scope` nor its class files
    /// have. Two threads may ask for the same class at once; the first answer counts.
    pub fn set_scope_finder(&mut self, scope: ScopeId, finder: ClassFinder) {
        if let Some(known) = self.shared.lock().unwrap().scopes.get_mut(&scope) {
            known.finder = Some(finder);
        }
    }

    /// The object [`Self::set_scope_loader`] gave a scope.
    pub fn scope_loader(&self, scope: ScopeId) -> Option<JRef> {
        self.shared.lock().unwrap().scopes.get(&scope)?.loader
    }

    /// Define a class from its bytes (`ClassLoader.defineClass`). `name` is the internal
    /// name the caller expects, if it does expect one.
    pub fn define_class_in(
        &mut self,
        scope: ScopeId,
        name: Option<&str>,
        bytes: &[u8],
    ) -> Result<Arc<ClassEntry>, VmError> {
        let mut entry = load_and_link_bytes(bytes)?;
        if let Some(wanted) = name.filter(|n| *n != entry.name) {
            let name = format!("{wanted} (wrong name: {})", entry.name);
            return Err(JavaFault::NoClassDefFoundError { name }.into());
        }
        entry.scope = scope;
        self.load_supertypes(&entry)?;
        let entry = Arc::new(entry);
        let mut s = self.shared.lock().unwrap();
        let known = s.classes.entry(entry.name.clone()).or_default();
        if known.contains_key(&scope) {
            let what = format!("duplicate class definition: {}", entry.name);
            return Err(JavaFault::IncompatibleClassChangeError { what }.into());
        }
        known.insert(scope, Arc::clone(&entry));
        s.finalizable_dirty = true;
        Ok(entry)
    }

    /// The class `name` means in `scope`, loaded and linked: its parents' if they have
    /// one, else its own.
    pub fn load_class_in(&mut self, scope: ScopeId, name: &str) -> Result<Arc<ClassEntry>, VmError> {
        if let Some(e) = self.lookups().named(scope, name) {
            return Ok(Arc::clone(e));
        }
        let entry = self.find_class_in(scope, name)?;
        self.lookups.put_named(scope, name, &entry);
        Ok(entry)
    }

    fn find_class_in(&mut self, scope: ScopeId, name: &str) -> Result<Arc<ClassEntry>, VmError> {
        let (chain, root) = {
            let s = self.shared.lock().unwrap();
            let mut chain = vec![scope];
            while let Some(&parent) = s.scope_parents.get(&chain[chain.len() - 1]) {
                if chain.len() == SCOPE_CHAIN_CAP {
                    break;
                }
                chain.push(parent);
            }
            if let Some(known) = s.classes.get(name) {
                if let Some(e) = chain.iter().find_map(|level| known.get(level)) {
                    return Ok(Arc::clone(e));
                }
            }
            let bytes = s.host_classes.iter().rev().find(|(n, _)| *n == name).map(|(_, b)| b.clone());
            (chain, bytes.ok_or_else(|| Arc::clone(&s.loader)))
        };
        // No lock is held from here on: a loader or finder may call back into the machine.
        if let Ok(bytes) = root.or_else(|loader| loader.find_class(name).ok_or(())) {
            return self.link_class_in(&chain, ScopeId::ROOT, name, &bytes);
        }
        for &level in chain.iter().rev() {
            let (bytes, finder) = {
                let s = self.shared.lock().unwrap();
                let Some(known) = s.scopes.get(&level) else { continue };
                (known.source.get(name).cloned(), known.finder.clone())
            };
            if let Some(bytes) = bytes {
                return self.link_class_in(&chain, level, name, &bytes);
            }
            if let Some(finder) = finder {
                if let Some(entry) = self.ask_finder(&finder, &chain, level, name)? {
                    return Ok(entry);
                }
            }
        }
        Err(JavaFault::NoClassDefFoundError { name: name.to_string() }.into())
    }

    fn ask_finder(
        &mut self,
        finder: &ClassFinder,
        chain: &[ScopeId],
        level: ScopeId,
        name: &str,
    ) -> Result<Option<Arc<ClassEntry>>, VmError> {
        // A finder that needs the class it is looking for does not have it.
        if self.finding.iter().any(|(s, n)| *s == level && n == name) {
            return Ok(None);
        }
        if self.finding.len() >= CLASS_DEPTH_CAP {
            return Err(JavaFault::StackOverflowError.into());
        }
        self.finding.push((level, name.to_string()));
        let answer = self.in_native(|m| finder(m, name));
        self.finding.pop();
        // It may have defined the class, or another thread was faster.
        let defined = self.shared.lock().unwrap().classes.get(name).and_then(|known| known.get(&level)).cloned();
        if let Some(entry) = defined {
            return Ok(Some(self.share_class(chain, level, name, entry)));
        }
        match answer? {
            Some(bytes) => self.link_class_in(chain, level, name, &bytes).map(Some),
            None => Ok(None),
        }
    }

    fn link_class_in(
        &mut self,
        chain: &[ScopeId],
        level: ScopeId,
        name: &str,
        bytes: &[u8],
    ) -> Result<Arc<ClassEntry>, VmError> {
        let mut entry = load_and_link_bytes(bytes)?;
        entry.scope = level;
        self.load_supertypes(&entry)?;
        Ok(self.share_class(chain, level, name, Arc::new(entry)))
    }

    /// A class exists only once its superclass and superinterfaces do.
    fn load_supertypes(&mut self, entry: &ClassEntry) -> Result<(), VmError> {
        let this = (entry.scope, entry.name.clone());
        if self.deriving.contains(&this) {
            return Err(JavaFault::ClassCircularityError { name: this.1 }.into());
        }
        if self.deriving.len() >= CLASS_DEPTH_CAP {
            return Err(JavaFault::StackOverflowError.into());
        }
        self.deriving.push(this);
        let mut supertypes = entry.super_name.iter().chain(&entry.interface_names);
        let loaded = supertypes.try_for_each(|name| self.load_class_in(entry.scope, name).map(drop));
        self.deriving.pop();
        loaded
    }

    /// Record what `name` means in `level` and the scopes of `chain` below it. If another
    /// thread was faster, its class counts.
    fn share_class(&mut self, chain: &[ScopeId], level: ScopeId, name: &str, entry: Arc<ClassEntry>) -> Arc<ClassEntry> {
        let mut s = self.shared.lock().unwrap();
        s.finalizable_dirty = true;
        let known = s.classes.entry(name.to_string()).or_default();
        let entry = Arc::clone(known.entry(level).or_insert(entry));
        for &below in chain.iter().take_while(|&&s| s != level) {
            known.entry(below).or_insert_with(|| Arc::clone(&entry));
        }
        entry
    }
}
