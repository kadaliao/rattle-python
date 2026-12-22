// Classes, objects, functions and attributes.

use crate::*;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

// Attribute names have numbers.

struct Interned {
    texts: Vec<Str>,
    numbers: Table2,
}

type Table2 = Dict<Str, i64>;

thread_local! {
    static INTERNED: Cell<Option<&'static RefCell<Interned>>> = const { Cell::new(None) };
    static BUILTINS: Cell<Option<&'static Vec<Class>>> = const { Cell::new(None) };
    static VERSION: Cell<u32> = const { Cell::new(1) };
    static NEXT_CLASS: Cell<u32> = const { Cell::new(1000) };
    // The classes of the program by module and name, and the modules that the program can see as values
    static CLASSES: Cell<Option<&'static Dict<V, V>>> = const { Cell::new(None) };
    static MODULES: Cell<Option<&'static V>> = const { Cell::new(None) };
    // Starts the modules that the program may import by name
    static IMPORTER: Cell<Option<Importer>> = const { Cell::new(None) };
    // sys.meta_path
    static META_PATH: Cell<Option<&'static V>> = const { Cell::new(None) };
}

#[derive(Clone, Copy)]
struct Importer(fn(&str) -> R<Option<V>>);

pub fn set_importer(f: fn(&str) -> R<Option<V>>) {
    IMPORTER.with(|slot| slot.set(Some(Importer(f))));
}

// importlib.import_module(name)
pub fn import_by_name(name: &V) -> R<V> {
    if let V::Dict(all) = sys_modules() {
        if let Some(m) = all.find(name)? {
            return Ok(m);
        }
    }
    let text = str_of(name)?;
    if let Some(Importer(f)) = IMPORTER.with(|slot| slot.get()) {
        if let Some(m) = f(text.as_str())? {
            return Ok(m);
        }
    }
    if let Some(m) = import_hooked(name)? {
        return Ok(m);
    }
    let e = raise(k::MODULE_NOT_FOUND_ERROR, &format!("No module named {}", repr(name)?.as_str()));
    if let V::Inst(i) = e.value() {
        i.set(n::name, name.clone());
    }
    Err(e)
}

// sys.meta_path, the finders that a program adds for modules that it makes itself
pub fn meta_path() -> V {
    META_PATH.with(|slot| match slot.get() {
        Some(all) => all.clone(),
        None => {
            let all: &'static V = Box::leak(Box::new(V::List(List::of(Vec::new()))));
            slot.set(Some(all));
            all.clone()
        }
    })
}

// Asks the finders of sys.meta_path for a module that the program doesn't have.
fn import_hooked(name: &V) -> R<Option<V>> {
    let finders = match META_PATH.with(|slot| slot.get()) {
        Some(V::List(all)) => all.items().clone(),
        _ => return Ok(None),
    };
    for finder in finders.iter() {
        if hasattr(finder, intern("find_spec"))? {
            let spec = call_method(intern("find_spec"), &[finder.clone(), name.clone(), V::None, V::None], &[])?;
            if matches!(spec, V::None) {
                continue;
            }
            let loader = getattr(&spec, intern("loader"))?;
            let mut made = V::None;
            if hasattr(&loader, intern("create_module"))? {
                made = call_method(intern("create_module"), &[loader.clone(), spec.clone()], &[])?;
            }
            if matches!(made, V::None) {
                made = module(str_of(name)?.as_str(), vec![(n::__spec__, spec.clone()), (n::__loader__, loader.clone())]);
            }
            setitem(&sys_modules(), name, &made)?;
            if hasattr(&loader, intern("exec_module"))? {
                call_method(intern("exec_module"), &[loader.clone(), made.clone()], &[])?;
            }
            if let V::Dict(all) = sys_modules() {
                if let Some(m) = all.find(name)? {
                    return Ok(Some(m));
                }
            }
            return Ok(Some(made));
        }
        if hasattr(finder, intern("find_module"))? {
            let loader = call_method(intern("find_module"), &[finder.clone(), name.clone(), V::None], &[])?;
            if !matches!(loader, V::None) {
                return Ok(Some(call_method(intern("load_module"), &[loader, name.clone()], &[])?));
            }
        }
    }
    Ok(None)
}

// `globals()[name] = x`
pub fn set_global(module: &V, name: &V, x: &V) -> R<()> {
    match name {
        V::Str(s) => setattr(module, intern_str(s), x),
        _ => Err(type_error("the names of globals are strings")),
    }
}

pub fn update_globals(module: &V, all: &V) -> R<()> {
    for k in collect(all)?.iter() {
        set_global(module, k, &getitem(all, k)?)?;
    }
    Ok(())
}

// A name that only globals()[name] = x may have set
pub fn late_global(module: &V, name: &str) -> R<V> {
    if let V::Module(m) = module {
        if let Some(v) = m.get(intern(name)) {
            return Ok(v);
        }
    }
    Err(undefined(name))
}

fn all_classes() -> &'static Dict<V, V> {
    CLASSES.with(|slot| match slot.get() {
        Some(all) => all,
        None => {
            let all: &'static Dict<V, V> = Box::leak(Box::new(Dict::new()));
            slot.set(Some(all));
            all
        }
    })
}

// Lets find_class() find it.
pub fn note_class(c: &Class) -> R<()> {
    all_classes().set(tuple(vec![V::Str(c.module()), V::Str(c.qualname())]), V::Class(c.clone()))
}

// The class with the name in the module, or None
pub fn find_class(module: &V, name: &V) -> R<V> {
    if let Some(c) = all_classes().find(&tuple(vec![module.clone(), name.clone()]))? {
        return Ok(c);
    }
    if text(module)?.is("builtins") {
        return builtin(text(name)?.as_str());
    }
    for (id, _) in BUILTIN_CLASSES.iter().enumerate() {
        let c = builtin_class(id as u32);
        if text(module)?.is(c.module().as_str()) && text(name)?.is(c.name().as_str()) {
            return Ok(V::Class(c));
        }
    }
    Ok(V::None)
}

// sys.modules
pub fn sys_modules() -> V {
    MODULES.with(|slot| match slot.get() {
        Some(all) => all.clone(),
        None => {
            let all: &'static V = Box::leak(Box::new(V::Dict(Dict::new())));
            slot.set(Some(all));
            all.clone()
        }
    })
}

pub fn note_module(m: &V) -> R<()> {
    setitem(&sys_modules(), &getattr(m, n::__name__)?, m)
}

pub fn forget_module(name: &str) {
    if let V::Dict(all) = sys_modules() {
        let _ = all.pop(&V::Str(Str::new(name)));
    }
}

// Registers the names that the program uses, after those of the runtime.
pub fn start_names(names: &[&str]) {
    let mut table = Interned { texts: Vec::new(), numbers: Dict::new() };
    for name in NAME_TEXTS.iter() {
        table.add(Str::new(name));
    }
    for name in names.iter() {
        table.add(Str::new(name));
    }
    INTERNED.with(|slot| slot.set(Some(Box::leak(Box::new(RefCell::new(table))))));
}

impl Interned {
    fn add(&mut self, name: Str) -> u32 {
        let i = self.texts.len() as u32;
        self.texts.push(name.clone());
        if self.numbers.set(name, i as i64).is_err() {
            return i;
        }
        i
    }
}

pub fn intern(name: &str) -> u32 {
    intern_str(&Str::new(name))
}

pub fn intern_str(name: &Str) -> u32 {
    match INTERNED.with(|slot| slot.get()) {
        Some(table) => {
            let mut table = table.borrow_mut();
            match table.numbers.find(name) {
                Ok(Some(i)) => i as u32,
                _ => table.add(name.clone()),
            }
        }
        None => 0,
    }
}

pub fn name_text(name: u32) -> Str {
    match INTERNED.with(|slot| slot.get()) {
        Some(table) => match table.borrow().texts.get(name as usize) {
            Some(s) => s.clone(),
            None => Str::new("?"),
        },
        None => Str::new("?"),
    }
}

// Attributes by name, in the order they came in
#[derive(Clone)]
pub struct Names {
    items: Vec<(u32, V)>,
    // Finds the items of a long list: 0 is free, and n + 1 is the item n.
    index: Vec<u32>,
}

const FEW: usize = 12;

impl Names {
    pub const fn new() -> Names {
        Names { items: Vec::new(), index: Vec::new() }
    }

    pub fn of(items: Vec<(u32, V)>) -> Names {
        let mut out = Names::new();
        for (name, v) in items {
            out.set(name, v);
        }
        out
    }

    #[inline]
    fn find(&self, name: u32) -> Option<usize> {
        if self.index.is_empty() {
            let mut i = 0;
            while i < self.items.len() {
                if self.items[i].0 == name {
                    return Some(i);
                }
                i += 1;
            }
            return None;
        }
        let mask = self.index.len() - 1;
        let mut at = name.wrapping_mul(0x9e37_79b9) as usize >> 7 & mask;
        loop {
            let slot = self.index[at] as usize;
            if slot == 0 {
                return None;
            }
            if self.items[slot - 1].0 == name {
                return Some(slot - 1);
            }
            at = (at + 1) & mask;
        }
    }

    #[inline]
    pub fn get(&self, name: u32) -> Option<&V> {
        match self.find(name) {
            Some(i) => Some(&self.items[i].1),
            None => None,
        }
    }

    pub fn has(&self, name: u32) -> bool {
        self.find(name).is_some()
    }

    // Returns the old value.
    pub fn set(&mut self, name: u32, v: V) -> Option<V> {
        if let Some(i) = self.find(name) {
            return Some(std::mem::replace(&mut self.items[i].1, v));
        }
        self.items.push((name, v));
        if self.items.len() > FEW {
            if self.items.len() * 2 > self.index.len() {
                self.rebuild();
            } else {
                self.place(self.items.len());
            }
        }
        None
    }

    fn place(&mut self, item: usize) {
        let mask = self.index.len() - 1;
        let mut at = self.items[item - 1].0.wrapping_mul(0x9e37_79b9) as usize >> 7 & mask;
        while self.index[at] != 0 {
            at = (at + 1) & mask;
        }
        self.index[at] = item as u32;
    }

    fn rebuild(&mut self) {
        self.index = Vec::new();
        if self.items.len() <= FEW {
            return;
        }
        let mut n = 32;
        while n < self.items.len() * 4 {
            n *= 2;
        }
        self.index.resize(n, 0);
        let mut i = 1;
        while i <= self.items.len() {
            self.place(i);
            i += 1;
        }
    }

    pub fn take(&mut self, name: u32) -> Option<V> {
        let i = self.find(name)?;
        let (_, v) = self.items.remove(i);
        self.rebuild();
        Some(v)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn items(&self) -> &Vec<(u32, V)> {
        &self.items
    }
}

// Classes

pub struct Class(Rc<ClassData>);

pub struct ClassData {
    id: u32,
    name: RefCell<Str>,
    bases: RefCell<Vec<Class>>,
    // The class itself and those above it, in the order in which attributes are looked up
    mro: RefCell<Vec<Class>>,
    attrs: RefCell<Names>,
    // The builtin class, other than object, that its objects also are
    layout: u32,
    meta: Option<Class>,
    // Which special methods the class has, as far as they change how attributes work
    flags: Cell<u32>,
    cache: RefCell<Vec<(u32, u32, Option<V>)>>,
    cache_version: Cell<u32>,
    // How to make an object, for classes whose objects are structs of the program
    make: RefCell<Option<Native>>,
    subclasses: RefCell<Vec<Class>>,
}

const HAS_GETATTR: u32 = 1;
const HAS_GETATTRIBUTE: u32 = 2;
const HAS_SETATTR: u32 = 4;
const HAS_DELATTR: u32 = 8;
const FLAGS_KNOWN: u32 = 16;
const HAS_NEW: u32 = 32;
const HAS_DEL: u32 = 128;
const HAS_EQ: u32 = 256;

// The flag that tells whether a class has a special method of the program, for those that are looked for all
// the time
#[inline]
fn special_flag(name: u32) -> u32 {
    match name {
        n::__eq__ | n::__ne__ => HAS_EQ,
        n::__hash__ => 512,
        n::__getitem__ => 1024,
        n::__setitem__ => 2048,
        n::__missing__ => 4096,
        n::__iter__ => 8192,
        n::__len__ => 16384,
        n::__bool__ => 32768,
        n::__contains__ => 65536,
        n::__call__ => 131072,
        n::__lt__ => 262144,
        _ => 0,
    }
}
// Whether a class took over a function of a builtin class, as in `__str__ = int.__str__`
const HAS_TAKEN: u32 = 64;

impl Clone for Class {
    #[inline]
    fn clone(&self) -> Class {
        Class(self.0.clone())
    }
}

pub fn builtin_class(id: u32) -> Class {
    BUILTINS.with(|all| {
        if let Some(all) = all.get() {
            return all[id as usize].clone();
        }
        {
            let mut made: Vec<Class> = Vec::with_capacity(BUILTIN_CLASSES.len());
            for (name, base) in BUILTIN_CLASSES.iter() {
                let id = made.len() as u32;
                let bases = if id == 0 { Vec::new() } else { vec![made[*base as usize].clone()] };
                let class = Class(Rc::new(ClassData {
                    id,
                    name: RefCell::new(Str::new(name)),
                    bases: RefCell::new(bases),
                    mro: RefCell::new(Vec::new()),
                    attrs: RefCell::new(Names::new()),
                    layout: id,
                    meta: None,
                    flags: Cell::new(FLAGS_KNOWN),
                    cache: RefCell::new(Vec::new()),
                    cache_version: Cell::new(0),
                    make: RefCell::new(None),
                    subclasses: RefCell::new(Vec::new()),
                }));
                let mut mro = vec![class.clone()];
                if id > 0 {
                    mro.extend(made[*base as usize].0.mro.borrow().iter().map(|c| c.clone()));
                }
                *class.0.mro.borrow_mut() = mro;
                made.push(class);
            }
            let made: &'static Vec<Class> = Box::leak(Box::new(made));
            all.set(Some(made));
            made[id as usize].clone()
        }
    })
}

impl Class {
    #[inline]
    pub fn id(&self) -> u32 {
        self.0.id
    }

    pub fn is_program(&self) -> bool {
        self.0.id >= BUILTIN_CLASSES.len() as u32
    }

    pub fn name(&self) -> Str {
        self.0.name.borrow().clone()
    }

    pub fn module(&self) -> Str {
        match self.own(n::__module__) {
            Some(V::Str(s)) => s,
            _ => Str::new(match self.id() {
                k::DEQUE..=k::ORDERED_DICT => "collections",
                k::GENERIC_ALIAS => "types",
                k::UNION => "typing",
                _ => if self.is_program() { "__main__" } else { "builtins" },
            }),
        }
    }

    pub fn qualname(&self) -> Str {
        match self.own(n::__qualname__) {
            Some(V::Str(s)) => s,
            _ => self.name(),
        }
    }

    pub fn layout(&self) -> u32 {
        self.0.layout
    }

    pub fn meta(&self) -> Option<&Class> {
        self.0.meta.as_ref()
    }

    pub fn address(&self) -> usize {
        address(&*self.0)
    }

    pub fn mro(&self) -> Vec<Class> {
        self.0.mro.borrow().clone()
    }

    pub fn bases(&self) -> Vec<Class> {
        self.0.bases.borrow().clone()
    }

    pub fn subclasses(&self) -> Vec<Class> {
        self.0.subclasses.borrow().clone()
    }

    #[inline]
    pub fn same(&self, other: &Class) -> bool {
        self.0.id == other.0.id
    }

    pub fn is_a(&self, other: &Class) -> bool {
        self.same(other) || self.0.mro.borrow().iter().any(|c| c.same(other))
    }

    pub fn is_builtin(&self, id: u32) -> bool {
        self.0.id == id || self.0.mro.borrow().iter().any(|c| c.0.id == id)
    }

    // An attribute of the class itself
    pub fn own(&self, name: u32) -> Option<V> {
        match self.0.attrs.borrow().get(name) {
            Some(v) => Some(v.clone()),
            None => None,
        }
    }

    pub fn own_names(&self) -> Vec<(u32, V)> {
        self.0.attrs.borrow().items().clone()
    }

    pub fn set_make(&self, make: Native) {
        *self.0.make.borrow_mut() = Some(make);
    }

    // An attribute of the class or of one above it
    #[inline]
    pub fn lookup(&self, name: u32) -> Option<V> {
        let version = VERSION.with(|v| v.get());
        let at = name as usize & 63;
        if self.0.cache_version.get() == version {
            if let Some(entry) = self.0.cache.borrow().get(at) {
                if entry.0 == name && entry.1 == version {
                    return entry.2.clone();
                }
            }
        }
        self.lookup_slow(name, version, at)
    }

    #[inline(never)]
    fn lookup_slow(&self, name: u32, version: u32, at: usize) -> Option<V> {
        let found = self.look(name, 0);
        let mut cache = self.0.cache.borrow_mut();
        if cache.is_empty() {
            cache.resize(64, (u32::MAX, 0, None));
        }
        cache[at] = (name, version, found.clone());
        self.0.cache_version.set(version);
        found
    }

    // Looks from a place in the order on.
    fn look(&self, name: u32, from: usize) -> Option<V> {
        for c in self.0.mro.borrow().iter().skip(from) {
            if let Some(v) = c.0.attrs.borrow().get(name) {
                return Some(v.clone());
            }
            if !c.is_program() {
                if let Some(v) = builtin_class_attr(c, name) {
                    return Some(v);
                }
            }
        }
        None
    }

    // A method that the program defined, rather than one of a builtin class
    #[inline]
    pub fn special(&self, name: u32) -> Option<V> {
        let flag = special_flag(name);
        if flag != 0 && self.flags() & flag == 0 {
            return None;
        }
        self.found_special(name)
    }

    // Whether the program compares or hashes objects of the class in its own way
    #[inline]
    pub fn is_plainly_equal(&self) -> bool {
        self.flags() & HAS_EQ == 0
    }

    fn found_special(&self, name: u32) -> Option<V> {
        match self.lookup(name) {
            Some(V::Func(f)) if f.is_builtin() && (self.flags() & HAS_TAKEN == 0 || !self.has_taken(name)) => None,
            Some(V::None) => None,
            found => found,
        }
    }

    // Whether a class of the program has the name itself, before a builtin one does
    fn has_taken(&self, name: u32) -> bool {
        self.0.mro.borrow().iter().find(|c| c.0.attrs.borrow().has(name)).is_some_and(|c| c.0.id > 1000)
    }

    pub fn set(&self, name: u32, v: V) {
        let old = self.0.attrs.borrow_mut().set(name, v);
        drop(old);
        if name == n::__name__ {
            if let Some(V::Str(s)) = self.own(n::__name__) {
                *self.0.name.borrow_mut() = s;
            }
        }
        touch();
        self.forget_flags();
    }

    // Its flags, and those of the classes that come from it, have to be found again.
    fn forget_flags(&self) {
        self.0.flags.set(0);
        for c in self.0.subclasses.borrow().iter() {
            c.forget_flags();
        }
    }

    pub fn unset(&self, name: u32) -> bool {
        let old = self.0.attrs.borrow_mut().take(name);
        touch();
        self.forget_flags();
        old.is_some()
    }

    #[inline]
    fn flags(&self) -> u32 {
        let flags = self.0.flags.get();
        if flags != 0 { flags } else { self.find_flags() }
    }

    fn find_flags(&self) -> u32 {
        let mut flags = FLAGS_KNOWN;
        for (name, flag) in [
            (n::__getattr__, HAS_GETATTR), (n::__getattribute__, HAS_GETATTRIBUTE), (n::__setattr__, HAS_SETATTR),
            (n::__delattr__, HAS_DELATTR), (n::__new__, HAS_NEW), (n::__del__, HAS_DEL),
        ] {
            if self.0.mro.borrow().iter().any(|c| c.0.attrs.borrow().has(name)) {
                flags |= flag;
            }
        }
        for c in self.0.mro.borrow().iter() {
            if c.0.attrs.borrow().items().iter().any(|(_, v)| matches!(v, V::Func(f) if f.is_builtin())) {
                flags |= HAS_TAKEN;
            }
        }
        // This one is needed to tell what is special.
        self.0.flags.set(flags);
        for name in [
            n::__eq__, n::__ne__, n::__hash__, n::__getitem__, n::__setitem__, n::__missing__, n::__iter__, n::__len__, n::__bool__,
            n::__contains__, n::__call__, n::__lt__,
        ] {
            if self.found_special(name).is_some() {
                flags |= special_flag(name);
            }
        }
        self.0.flags.set(flags);
        flags
    }
}

fn touch() {
    VERSION.with(|v| v.set(v.get() + 1));
}

impl Value for Class {
    fn to_v(&self) -> V {
        V::Class(self.clone())
    }
    fn from_v(v: &V) -> R<Class> {
        match v {
            V::Class(c) => Ok(c.clone()),
            _ => Err(raise(k::SYSTEM_ERROR, "the compiled program expected a class")),
        }
    }
    fn repr(&self, out: &mut String) -> R<()> {
        repr_v(&V::Class(self.clone()), out)
    }
    fn equal(&self, other: &Class) -> R<bool> {
        Ok(self.same(other))
    }
    fn less(&self, _other: &Class) -> R<bool> {
        Err(no_order("<", "type", "type"))
    }
    fn hash(&self) -> R<i64> {
        Ok(hash_int((self.address() >> 4) as i64))
    }
    fn truth(&self) -> R<bool> {
        Ok(true)
    }
}

// C3: merges the orders of the bases.
fn find_mro(class: &Class, bases: &Vec<Class>) -> R<Vec<Class>> {
    let mut lists: Vec<Vec<Class>> = bases.iter().map(|b| b.mro()).collect();
    lists.push(bases.clone());
    let mut out = vec![class.clone()];
    loop {
        lists.retain(|l| !l.is_empty());
        if lists.is_empty() {
            return Ok(out);
        }
        let mut next = None;
        for l in lists.iter() {
            let first = &l[0];
            if !lists.iter().any(|m| m.iter().skip(1).any(|c| c.same(first))) {
                next = Some(first.clone());
                break;
            }
        }
        match next {
            Some(c) => {
                for l in lists.iter_mut() {
                    if l[0].same(&c) {
                        l.remove(0);
                    }
                }
                out.push(c);
            }
            None => {
                let names: Vec<String> = bases.iter().map(|b| b.name().as_str().to_string()).collect();
                return Err(type_error(&format!(
                    "Cannot create a consistent method resolution order (MRO) for bases {}", names.join(", "))));
            }
        }
    }
}

// type(name, bases, attrs), without the hooks that `class` runs
pub fn build_class(name: &Str, bases: Vec<Class>, attrs: Names, meta: Option<Class>) -> R<Class> {
    let bases = if bases.is_empty() { vec![builtin_class(k::OBJECT)] } else { bases };
    let mut layout = 0;
    for b in bases.iter() {
        let l = b.layout();
        if l != 0 {
            // Exceptions of all kinds look the same.
            let exceptions = builtin_is(l, k::BASE_EXCEPTION) && builtin_is(layout, k::BASE_EXCEPTION);
            if layout != 0 && layout != l && !exceptions && !builtin_is(layout, l) && !builtin_is(l, layout) {
                return Err(type_error("multiple bases have instance lay-out conflict"));
            }
            if layout == 0 || builtin_is(l, layout) {
                layout = l;
            }
        }
        if matches!(b.id(), k::BOOL | k::FUNCTION | k::NONE | k::RANGE | k::SLICE) {
            return Err(type_error(&format!("type '{}' is not an acceptable base type", b.name().as_str())));
        }
    }
    let mut meta = meta;
    for b in bases.iter() {
        if let Some(m) = b.meta() {
            match &meta {
                Some(own) if own.is_a(m) => {}
                Some(own) if !m.is_a(own) => {
                    return Err(type_error("metaclass conflict: the metaclass of a derived class must be a (non-strict) \
subclass of the metaclasses of all its bases"));
                }
                _ => meta = Some(m.clone()),
            }
        }
    }
    let id = NEXT_CLASS.with(|n| {
        n.set(n.get() + 1);
        n.get()
    });
    let class = Class(Rc::new(ClassData {
        id,
        name: RefCell::new(name.clone()),
        bases: RefCell::new(bases.clone()),
        mro: RefCell::new(Vec::new()),
        attrs: RefCell::new(attrs),
        layout,
        meta,
        flags: Cell::new(0),
        cache: RefCell::new(Vec::new()),
        cache_version: Cell::new(0),
        make: RefCell::new(None),
        subclasses: RefCell::new(Vec::new()),
    }));
    let mro = find_mro(&class, &bases)?;
    *class.0.mro.borrow_mut() = mro;
    for b in bases.iter() {
        b.0.subclasses.borrow_mut().push(class.clone());
    }
    let defines = |name: u32| class.0.attrs.borrow().has(name);
    if defines(n::__eq__) && !defines(n::__hash__) {
        class.0.attrs.borrow_mut().set(n::__hash__, V::None);
    }
    Ok(class)
}

// The hooks that a new class runs: __set_name__ of its attributes, and __init_subclass__ of its bases
pub fn finish_class(class: &Class, kw: &[Kw]) -> R<()> {
    for (name, v) in class.own_names().iter() {
        if let V::Inst(_) | V::Obj(_) = v {
            call_special(v, n::__set_name__, &[V::Class(class.clone()), V::Str(name_text(*name))])?;
        }
    }
    // __init_subclass__ and __class_getitem__ are class methods without saying so.
    for name in [n::__init_subclass__, n::__class_getitem__] {
        if let Some(V::Func(f)) = class.own(name) {
            class.set(name, V::ClassMethod(Rc::new(V::Func(f))));
        }
    }
    if let Some(hook) = class.look(n::__init_subclass__, 1) {
        if !matches!(&hook, V::Func(f) if f.is_builtin()) {
            let hook = match hook {
                V::ClassMethod(f) => (*f).clone(),
                other => other,
            };
            call(&hook, &[V::Class(class.clone())], kw)?;
            return Ok(());
        }
    }
    if !kw.is_empty() {
        return Err(type_error(&format!("{}.__init_subclass__() takes no keyword arguments", class.name().as_str())));
    }
    Ok(())
}

fn class_bases(bases: &[V]) -> R<Vec<Class>> {
    let mut out = Vec::new();
    for b in bases.iter() {
        match b {
            V::Class(c) => out.push(c.clone()),
            other => match getattr_or(other, intern("__mro_entries__"), None)? {
                Some(f) => out.extend(class_bases(&collect(&call(&f, &[tuple(bases.to_vec())], &[])?)?)?),
                None => return Err(type_error("bases must be types")),
            },
        }
    }
    Ok(out)
}

fn attrs_of(ns: &V) -> R<Names> {
    let mut attrs = Names::new();
    let ns = match payload(ns) {
        Some(base) if !matches!(base, V::None) => base,
        _ => ns.clone(),
    };
    match &ns {
        V::Dict(d) => {
            for (k, v) in d.pairs() {
                match &k {
                    V::Str(s) => {
                        attrs.set(intern_str(s), v);
                    }
                    _ => return Err(type_error("attribute names must be strings")),
                }
            }
        }
        _ => return Err(type_error("type.__new__() argument 3 must be dict")),
    }
    Ok(attrs)
}

// type.__new__(meta, name, bases, ns, **kw)
pub fn type_new(meta: &Class, name: &V, bases: &V, ns: &V, kw: &[Kw]) -> R<V> {
    let name = match name {
        V::Str(s) => s.clone(),
        _ => return Err(type_error("type.__new__() argument 1 must be str")),
    };
    let meta = if meta.id() == k::TYPE { None } else { Some(meta.clone()) };
    let class = build_class(&name, class_bases(&collect(bases)?)?, attrs_of(ns)?, meta)?;
    finish_class(&class, kw)?;
    note_class(&class)?;
    Ok(V::Class(class))
}

// The metaclass of a new class: the most derived one of its own and those of its bases
fn find_meta(bases: &Vec<Class>, kw: &mut Vec<Kw>) -> R<Option<V>> {
    let mut meta = None;
    if let Some(i) = kw.iter().position(|(name, _)| name.is("metaclass")) {
        meta = Some(kw.remove(i).1);
    }
    if let Some(m) = &meta {
        if !matches!(m, V::Class(_)) {
            return Ok(meta);
        }
    }
    for b in bases.iter() {
        if let Some(m) = b.meta() {
            meta = match meta {
                Some(V::Class(own)) if own.is_a(m) => Some(V::Class(own)),
                _ => Some(V::Class(m.clone())),
            };
        }
    }
    if let Some(V::Class(m)) = &meta {
        if m.id() == k::TYPE {
            return Ok(None);
        }
    }
    Ok(meta)
}

// The namespace that the body of `class` fills: a dict, or what __prepare__ of the metaclass gives
pub fn class_namespace(name: &str, module: &str, qualname: &str, bases: &[V], kw: &[Kw]) -> R<V> {
    let mut kw = kw.to_vec();
    let mut ns = V::Dict(Dict::new());
    if let Some(meta) = find_meta(&class_bases(bases)?, &mut kw)? {
        if let Some(f) = getattr_or(&meta, n::__prepare__, None)? {
            ns = call(&f, &[V::Str(Str::new(name)), tuple(bases.to_vec())], &kw)?;
        }
    }
    setitem(&ns, &V::Str(Str::new("__module__")), &V::Str(Str::new(module)))?;
    setitem(&ns, &V::Str(Str::new("__qualname__")), &V::Str(Str::new(qualname)))?;
    Ok(ns)
}

// `class name(*bases, **kw)`, once its body has run
pub fn make_class(name: &str, bases: &[V], ns: &V, kw: &[Kw]) -> R<V> {
    let mut kw = kw.to_vec();
    let classes = class_bases(bases)?;
    let name = V::Str(Str::new(name));
    if classes.len() != bases.len() || bases.iter().any(|b| !matches!(b, V::Class(_))) {
        setitem(ns, &V::Str(Str::new("__orig_bases__")), &tuple(bases.to_vec()))?;
    }
    let bases = tuple(classes.iter().map(|c| V::Class(c.clone())).collect());
    match find_meta(&classes, &mut kw)? {
        Some(meta) => call(&meta, &[name, bases, ns.clone()], &kw),
        None => type_new(&builtin_class(k::TYPE), &name, &bases, ns, &kw),
    }
}

// Objects

pub struct Instance {
    class: RefCell<Class>,
    attrs: RefCell<Names>,
    // Has the attributes instead of `attrs` once the program has asked for __dict__
    dict: RefCell<Option<Dict<V, V>>>,
    // The list, dict and so on of an object whose class comes from a builtin one
    base: RefCell<V>,
    // The hash of the tuple in it, or -1 before anybody has asked for it
    hash: Cell<i64>,
    // Whether `__del__` has run
    finished: Cell<bool>,
    watch: Watch,
}

impl Drop for Instance {
    fn drop(&mut self) {
        if self.finished.get() || self.class.borrow().flags() & HAS_DEL == 0 {
            return;
        }
        // The method gets a new object with all that this one had, and may keep it.
        let again = Rc::new(Instance {
            class: RefCell::new(self.class()),
            attrs: RefCell::new(self.attrs.replace(Names::new())),
            dict: RefCell::new(self.dict.replace(None)),
            base: RefCell::new(self.base.replace(V::None)),
            hash: Cell::new(self.hash.get()),
            finished: Cell::new(true),
            watch: self.watch.moved(),
        });
        run_del(&V::Inst(again));
    }
}

fn run_del(v: &V) {
    if let Err(e) = call_method(n::__del__, &[v.clone()], &[]) {
        ignored(&e, "a finalizer");
    }
}

// An exception that nothing can catch
pub fn ignored(e: &Exc, place: &str) {
    flush_output();
    eprintln!("Exception ignored in {}:\n{}", place, e.describe());
}

// What the values at the end of the program still have to do. CPython asks each object once, the oldest first.
pub fn finalize(all: Vec<V>) {
    let mut seen: HashSet<usize> = HashSet::new();
    let mut found = Vec::new();
    let mut todo = all;
    todo.reverse();
    while let Some(v) = todo.pop() {
        let mut parts: Vec<V> = Vec::new();
        match &v {
            V::List(l) => if seen.insert(identity(&v)) {
                parts = l.items();
            },
            V::Tuple(t) => if seen.insert(identity(&v)) {
                parts = t.iter().cloned().collect();
            },
            V::Set(s) => if seen.insert(identity(&v)) {
                parts = s.items();
            },
            V::Dict(d) => if seen.insert(identity(&v)) {
                for (_, x) in d.pairs() {
                    parts.push(x);
                }
            },
            V::Inst(i) => if seen.insert(identity(&v)) {
                if i.class().flags() & HAS_DEL != 0 {
                    found.push(v.clone());
                }
                parts.push(i.base());
                for (_, x) in i.items() {
                    parts.push(x);
                }
            },
            _ => {}
        }
        parts.reverse();
        todo.extend(parts);
    }
    for v in found.iter() {
        if let V::Inst(i) = v {
            if !i.finished.replace(true) {
                run_del(v);
            }
        }
    }
}

impl Instance {
    pub fn kept_hash(&self) -> &Cell<i64> {
        &self.hash
    }

    pub fn watch(&self) -> &Watch {
        &self.watch
    }

    pub fn new(class: &Class, base: V) -> Rc<Instance> {
        Rc::new(Instance { class: RefCell::new(class.clone()), attrs: RefCell::new(Names::new()), dict: RefCell::new(None),
            base: RefCell::new(base), hash: Cell::new(-1), finished: Cell::new(false), watch: Watch::new() })
    }

    pub fn class(&self) -> Class {
        self.class.borrow().clone()
    }

    pub fn base(&self) -> V {
        self.base.borrow().clone()
    }

    pub fn set_base(&self, v: V) {
        *self.base.borrow_mut() = v;
        self.hash.set(-1);
    }

    #[inline]
    pub fn get(&self, name: u32) -> Option<V> {
        match self.attrs.borrow().get(name) {
            Some(v) => Some(v.clone()),
            None => match &*self.dict.borrow() {
                Some(d) => match d.find(&V::Str(name_text(name))) {
                    Ok(found) => found,
                    Err(_) => None,
                },
                None => None,
            },
        }
    }

    #[inline]
    pub fn set(&self, name: u32, v: V) {
        let dict = self.dict.borrow().clone();
        let old = match dict {
            // A key that is text always fits.
            Some(d) => {
                let _ = d.set(V::Str(name_text(name)), v);
                None
            }
            None => self.attrs.borrow_mut().set(name, v),
        };
        drop(old);
    }

    pub fn take(&self, name: u32) -> Option<V> {
        let dict = self.dict.borrow().clone();
        match dict {
            Some(d) => match d.take(&V::Str(name_text(name))) {
                Ok(old) => old,
                Err(_) => None,
            },
            None => self.attrs.borrow_mut().take(name),
        }
    }

    pub fn items(&self) -> Vec<(u32, V)> {
        match &*self.dict.borrow() {
            Some(d) => {
                let mut out = Vec::new();
                for (name, v) in d.pairs() {
                    if let V::Str(s) = &name {
                        out.push((intern_str(s), v));
                    }
                }
                out
            }
            None => self.attrs.borrow().items().clone(),
        }
    }

    // The dict that has the attributes from now on
    pub fn dict(&self) -> Dict<V, V> {
        if let Some(d) = &*self.dict.borrow() {
            return d.clone();
        }
        let old = self.attrs.replace(Names::new());
        let pairs = old.items.into_iter().map(|(name, v)| (V::Str(name_text(name)), v)).collect();
        let d = match Dict::of_unique(pairs) {
            Ok(d) => d,
            Err(_) => Dict::new(),
        };
        *self.dict.borrow_mut() = Some(d.clone());
        d
    }

    pub fn set_dict(&self, d: &Dict<V, V>) {
        let old = (self.attrs.replace(Names::new()), self.dict.replace(Some(d.clone())));
        drop(old);
    }
}

pub fn new_exception(class: &Class, args: &[V]) -> V {
    let i = Instance::new(class, V::None);
    init_exception(&i, args);
    V::Inst(i)
}

pub fn init_exception(i: &Rc<Instance>, args: &[V]) {
    i.set(n::args, tuple(args.to_vec()));
    let class = i.class();
    if class.is_builtin(k::STOP_ITERATION) {
        i.set(n::value, match args.get(0) {
            Some(v) => v.clone(),
            None => V::None,
        });
    } else if class.is_builtin(k::SYSTEM_EXIT) {
        i.set(n::code, match args.get(0) {
            Some(v) => v.clone(),
            None => V::None,
        });
    } else if class.is_builtin(k::OS_ERROR) && args.len() >= 2 {
        i.set(n::errno, args[0].clone());
        i.set(n::strerror, args[1].clone());
        i.set(n::filename, match args.get(2) {
            Some(v) => v.clone(),
            None => V::None,
        });
        i.set(n::args, tuple(args[..2].to_vec()));
    } else if class.is_builtin(k::SYNTAX_ERROR) {
        i.set(intern("msg"), args.first().cloned().unwrap_or(V::None));
        let place = args.get(1).and_then(|p| collect(p).ok()).unwrap_or_default();
        for (at, name) in ["filename", "lineno", "offset", "text", "end_lineno", "end_offset"].iter().enumerate() {
            i.set(intern(name), place.get(at).cloned().unwrap_or(V::None));
        }
    } else if args.len() == 5 && (class.is_builtin(k::UNICODE_DECODE_ERROR) || class.is_builtin(k::UNICODE_ENCODE_ERROR)) {
        i.set(n::encoding, args[0].clone());
        i.set(n::object, args[1].clone());
        i.set(n::start, args[2].clone());
        i.set(n::end, args[3].clone());
        i.set(n::reason, args[4].clone());
    }
}

// The value of a builtin type inside an object, V::None when there is none
pub fn payload(v: &V) -> Option<V> {
    match v {
        V::Inst(i) => Some(i.base()),
        _ => None,
    }
}

// A builtin value, also where a class of the program comes from its type
pub fn plain(v: &V) -> V {
    match v {
        V::Inst(i) => match i.base() {
            V::None => v.clone(),
            base => base,
        },
        _ => v.clone(),
    }
}

#[inline]
pub fn class_of(v: &V) -> Class {
    match v {
        V::Inst(i) => i.class(),
        V::Obj(o) => o.class(),
        V::Class(c) => match c.meta() {
            Some(m) => m.clone(),
            None => builtin_class(k::TYPE),
        },
        _ => builtin_class(class_id(v)),
    }
}

pub fn class_id(v: &V) -> u32 {
    match v {
        V::None => k::NONE,
        V::Bool(_) => k::BOOL,
        V::Int(_) | V::Big(_) => k::INT,
        V::Float(_) => k::FLOAT,
        V::Str(_) => k::STR,
        V::Complex(_) => k::COMPLEX,
        V::Bytes(_) => k::BYTES,
        V::ByteArray(_) => k::BYTEARRAY,
        V::Tuple(_) => k::TUPLE,
        V::List(_) => k::LIST,
        V::Dict(d) => d.kind(),
        V::Deque(_) => k::DEQUE,
        V::Set(_) => k::SET,
        V::Frozen(_) => k::FROZENSET,
        V::Range(_) => k::RANGE,
        V::Slice(_) => k::SLICE,
        V::View(view) => match view.0 {
            'k' => k::DICT_KEYS,
            'v' => k::DICT_KEYS + 1,
            _ => k::DICT_KEYS + 2,
        },
        V::Func(f) => if f.is_builtin() { k::BUILTIN_FUNCTION } else { k::FUNCTION },
        V::Bound(b) => match &b.0 {
            V::Func(f) if f.is_builtin() => k::BUILTIN_FUNCTION,
            _ => k::METHOD,
        },
        V::Class(_) => k::TYPE,
        V::Inst(i) => i.class().id(),
        V::Obj(o) => o.class().id(),
        V::Iter(it) => it.0.kind(),
        V::Module(_) => k::MODULE,
        V::Property(_) => k::PROPERTY,
        V::Static(_) => k::STATICMETHOD,
        V::ClassMethod(_) => k::CLASSMETHOD,
        V::Super(_) => k::SUPER,
        V::File(f) => f.class_id(),
        V::NotImplemented => k::NOT_IMPLEMENTED,
        V::Ellipsis => k::ELLIPSIS,
    }
}

pub fn type_name(v: &V) -> String {
    if let V::Obj(o) = v {
        if o.as_array().is_some() {
            return "array.array".to_string();
        }
    }
    let class = class_of(v);
    if let Some(V::Str(module)) = class.own(n::__module__) {
        // What is written in C elsewhere shows the module.
        if matches!(module.as_str(), "datetime" | "decimal") {
            return format!("{}.{}", module.as_str(), class.name().as_str());
        }
    }
    class.name().as_str().to_string()
}

// Functions

pub struct Sig {
    pub name: &'static str,
    // The name of each parameter, its kind and whether it has a default. The kinds are `/` for one
    // that is only positional, ` ` for a usual one, `*` for *args, `k` for one that is only a keyword,
    // and `2` for **kwargs.
    pub params: &'static [(&'static str, char, bool)],
    // How many arguments a plain call has that gives all of them in place, or -1 if there is no such call
    pub plain: i64,
    // As co_flags: what the parameters are, and whether it is a generator or a coroutine
    pub flags: i64,
    pub file: &'static str,
    pub line: i64,
}

pub enum Code {
    // Takes one value for each parameter.
    Full(Rc<dyn Fn(&[V]) -> R<V>>),
    // Sees the arguments as they come.
    Native(Native),
}

pub struct Func {
    pub sig: &'static Sig,
    defaults: RefCell<Vec<V>>,
    code: Code,
    attrs: RefCell<Names>,
}

pub fn function(sig: &'static Sig, defaults: Vec<V>, attrs: Vec<(u32, V)>, code: Rc<dyn Fn(&[V]) -> R<V>>) -> V {
    V::Func(Rc::new(Func {
        sig, defaults: RefCell::new(defaults), code: Code::Full(code), attrs: RefCell::new(Names::of(attrs)),
    }))
}

static NATIVE: Sig = Sig { name: "builtin", params: &[], plain: -1, flags: UNBOUND, file: "", line: 0 };
static NATIVE_METHOD: Sig = Sig { name: "builtin", params: &[], plain: -1, flags: 0, file: "", line: 0 };

// A function that an object of a class with it as an attribute gives as it is
const UNBOUND: i64 = 1024;

pub fn native(name: &str, code: Native) -> V {
    native_with(&NATIVE, name, code)
}

// A function that becomes a method
pub fn native_method(name: &str, code: Native) -> V {
    native_with(&NATIVE_METHOD, name, code)
}

fn native_with(sig: &'static Sig, name: &str, code: Native) -> V {
    V::Func(Rc::new(Func {
        sig,
        defaults: RefCell::new(Vec::new()),
        code: Code::Native(code),
        attrs: RefCell::new(Names::of(vec![(n::__name__, V::Str(Str::new(name)))])),
    }))
}

// The same for arguments that are all given by place, if they fit
fn bind_plain(sig: &'static Sig, defaults: &Vec<V>, args: &[V]) -> Option<Vec<V>> {
    let mut out = Vec::with_capacity(sig.params.len());
    let mut next = 0;
    let mut next_default = 0;
    let mut has_star = false;
    for (_, kind, has_default) in sig.params.iter() {
        let default = if *has_default {
            next_default += 1;
            defaults.get(next_default - 1)
        } else {
            None
        };
        out.push(match *kind {
            '*' => {
                has_star = true;
                if next < args.len() { V::Tuple(Rc::from(&args[next..])) } else { empty_tuple() }
            }
            '2' => V::Dict(Dict::new()),
            'k' => default?.clone(),
            _ => {
                next += 1;
                match args.get(next - 1) {
                    Some(v) => v.clone(),
                    None => default?.clone(),
                }
            }
        });
    }
    if args.len() > next && !has_star { None } else { Some(out) }
}

// Gives each parameter of a function its value.
#[inline(never)]
pub fn bind_args(sig: &'static Sig, qualname: &str, defaults: &[V], args: &[V], kw: &[Kw]) -> R<Vec<V>> {
    let params = sig.params;
    let mut out: Vec<Option<V>> = Vec::with_capacity(params.len());
    let mut next = 0;
    let mut positional = 0;
    let mut rest = None;
    let mut has_star = false;
    for (_, kind, _) in params.iter() {
        match *kind {
            '/' | ' ' => {
                positional += 1;
                out.push(match args.get(next) {
                    Some(v) => Some(v.clone()),
                    None => None,
                });
                next += 1;
            }
            '*' => {
                has_star = true;
                out.push(Some(tuple(if next < args.len() { args[next..].to_vec() } else { Vec::new() })));
            }
            '2' => {
                let more = Dict::new();
                out.push(Some(V::Dict(more.clone())));
                rest = Some(more);
            }
            _ => out.push(None),
        }
    }
    if args.len() > positional && !has_star {
        return Err(too_many(sig, qualname, args.len(), positional));
    }
    for (name, v) in kw.iter() {
        let mut found = false;
        let mut i = 0;
        while i < params.len() {
            let (own, kind, _) = params[i];
            if (kind == ' ' || kind == 'k') && name.is(own) {
                if out[i].is_some() {
                    return Err(type_error(&format!("{}() got multiple values for argument '{}'", qualname, own)));
                }
                out[i] = Some(v.clone());
                found = true;
                break;
            }
            i += 1;
        }
        if !found {
            match &rest {
                Some(more) => more.set(V::Str(name.clone()), v.clone())?,
                None => {
                    let mut only: Vec<&str> = Vec::new();
                    for (own, kind, _) in params.iter() {
                        if *kind == '/' && kw.iter().any(|(n, _)| n.is(own)) {
                            only.push(own);
                        }
                    }
                    if !only.is_empty() {
                        return Err(type_error(&format!(
                            "{}() got some positional-only arguments passed as keyword arguments: '{}'", qualname, only.join(", "))));
                    }
                    return Err(type_error(&format!(
                        "{}() got an unexpected keyword argument '{}'", qualname, name.as_str())));
                }
            }
        }
    }
    let mut full = Vec::with_capacity(params.len());
    let mut missing = Vec::new();
    let mut only_keywords = false;
    let mut next_default = 0;
    let mut i = 0;
    for v in out {
        let (name, kind, has_default) = params[i];
        let default = if has_default {
            next_default += 1;
            defaults.get(next_default - 1)
        } else {
            None
        };
        match (v, default) {
            (Some(v), _) => full.push(v),
            (None, Some(v)) => full.push(v.clone()),
            (None, None) => {
                missing.push(format!("'{}'", name));
                only_keywords = kind == 'k';
            }
        }
        i += 1;
    }
    if !missing.is_empty() {
        let count = missing.len();
        let list = if count == 1 {
            missing[0].clone()
        } else if count == 2 {
            missing.join(" and ")
        } else {
            format!("{}, and {}", missing[..count - 1].join(", "), missing[count - 1])
        };
        return Err(type_error(&format!(
            "{}() missing {} required {} argument{}: {}", qualname, count,
            if only_keywords { "keyword-only" } else { "positional" }, if count == 1 { "" } else { "s" }, list)));
    }
    Ok(full)
}

fn too_many(sig: &'static Sig, qualname: &str, given: usize, most: usize) -> Exc {
    let least = most - sig.params.iter().filter(|p| p.2 && p.1 != 'k').count();
    let takes = if least < most { format!("from {} to {}", least, most) } else { format!("{}", most) };
    type_error(&format!(
        "{}() takes {} positional argument{} but {} {} given", qualname, takes,
        if most == 1 && least == most { "" } else { "s" }, given, if given == 1 { "was" } else { "were" }))
}

impl Func {
    #[inline]
    pub fn call(&self, args: &[V], kw: &[Kw]) -> R<V> {
        match &self.code {
            Code::Full(code) => {
                if is_deep() {
                    return Err(too_deep());
                }
                if args.len() as i64 == self.sig.plain && kw.is_empty() {
                    return code(args);
                }
                let quick = if kw.is_empty() { bind_plain(self.sig, &self.defaults.borrow(), args) } else { None };
                let all = match quick {
                    Some(all) => all,
                    None => bind_args(self.sig, self.qualname().as_str(), &self.defaults.borrow().clone(), args, kw)?,
                };
                code(&all)
            }
            Code::Native(code) => code(args, kw),
        }
    }

    pub fn is_builtin(&self) -> bool {
        matches!(self.code, Code::Native(_)) || self.sig.flags & UNBOUND != 0
    }

    fn kwdefaults(&self) -> R<V> {
        let out: Dict<V, V> = Dict::new();
        let mut at = 0;
        for (name, kind, has_default) in self.sig.params.iter() {
            if *has_default {
                if let (Some(v), 'k') = (self.defaults.borrow().get(at), *kind) {
                    out.set(V::Str(Str::new(name)), v.clone())?;
                }
                at += 1;
            }
        }
        Ok(if out.len() == 0 { V::None } else { V::Dict(out) })
    }

    // __code__, with what inspect looks at
    fn code_object(&self) -> R<V> {
        let mut names = Vec::new();
        // Parameters that only have a name come before *args there.
        for kinds in ["/ ", "k", "*", "2"] {
            for (name, kind, _) in self.sig.params.iter() {
                if kinds.contains(*kind) {
                    names.push(V::Str(Str::new(name)));
                }
            }
        }
        let count = |kinds: &str| V::Int(self.sig.params.iter().filter(|(_, kind, _)| kinds.contains(*kind)).count() as i64);
        let code = Instance::new(&builtin_class(k::CODE), V::None);
        code.set(n::co_name, V::Str(Str::new(self.sig.name)));
        code.set(n::co_qualname, V::Str(self.qualname()));
        code.set(n::co_nlocals, V::Int(names.len() as i64));
        code.set(n::co_varnames, tuple(names));
        code.set(n::co_argcount, count("/ "));
        code.set(n::co_posonlyargcount, count("/"));
        code.set(n::co_kwonlyargcount, count("k"));
        code.set(n::co_flags, V::Int(self.sig.flags));
        code.set(n::co_filename, V::Str(Str::new(self.sig.file)));
        code.set(n::co_firstlineno, V::Int(self.sig.line));
        for name in [n::co_consts, n::co_names, n::co_freevars] {
            code.set(name, tuple(Vec::new()));
        }
        Ok(V::Inst(code))
    }

    pub fn name(&self) -> Str {
        match self.attrs.borrow().get(n::__name__) {
            Some(V::Str(s)) => s.clone(),
            _ => Str::new(self.sig.name),
        }
    }

    pub fn qualname(&self) -> Str {
        match self.attrs.borrow().get(n::__qualname__) {
            Some(V::Str(s)) => s.clone(),
            _ => self.name(),
        }
    }

    pub fn get(&self, name: u32) -> Option<V> {
        match self.attrs.borrow().get(name) {
            Some(v) => Some(v.clone()),
            None => None,
        }
    }

    pub fn defaults(&self) -> V {
        let defaults = self.defaults.borrow();
        let mut out = Vec::new();
        let mut i = 0;
        for (_, kind, has) in self.sig.params.iter() {
            if *has {
                if *kind != 'k' {
                    if let Some(v) = defaults.get(i) {
                        out.push(v.clone());
                    }
                }
                i += 1;
            }
        }
        if out.is_empty() { V::None } else { tuple(out) }
    }
}

#[inline]
pub fn call(f: &V, args: &[V], kw: &[Kw]) -> R<V> {
    match f {
        V::Func(f) => f.call(args, kw),
        V::Bound(b) => call_first(&b.0, &b.1, args, kw),
        V::Class(c) => construct(c, args, kw),
        _ => call_object(f, args, kw),
    }
}

// Calls with one more argument in front.
fn call_first(f: &V, first: &V, args: &[V], kw: &[Kw]) -> R<V> {
    let mut all = Vec::with_capacity(args.len() + 1);
    all.push(first.clone());
    all.extend_from_slice(args);
    call(f, &all, kw)
}

#[inline(never)]
fn call_object(f: &V, args: &[V], kw: &[Kw]) -> R<V> {
    match f {
        V::Inst(_) | V::Obj(_) => {
            let mut all = Vec::with_capacity(args.len() + 1);
            all.push(f.clone());
            all.extend_from_slice(args);
            if let V::Obj(o) = f {
                if let Some(out) = o.call(n::__call__, &all, kw)? {
                    return Ok(out);
                }
            }
            if let Some(method) = class_of(f).special(n::__call__) {
                return match &method {
                    V::Func(m) => m.call(&all, kw),
                    _ => call(&bind_attr(&method, f)?, args, kw),
                };
            }
        }
        V::Static(inner) => return call(inner, args, kw),
        _ => {}
    }
    Err(type_error(&format!("'{}' object is not callable", type_name(f))))
}

// Makes an object of a class.
pub fn construct(c: &Class, args: &[V], kw: &[Kw]) -> R<V> {
    if let Some(meta) = c.meta() {
        if let Some(f) = meta.special(n::__call__) {
            return call_first(&f, &V::Class(c.clone()), args, kw);
        }
    }
    construct_plain(c, args, kw)
}

// type.__call__(c, *args, **kw)
pub fn construct_plain(c: &Class, args: &[V], kw: &[Kw]) -> R<V> {
    let make = c.0.make.borrow().clone();
    if let Some(make) = make {
        return make(args, kw);
    }
    if !c.is_program() {
        return construct_builtin(c.id(), args, kw);
    }
    if c.layout() == k::TYPE {
        // A metaclass makes a class.
        let mut all = vec![V::Class(c.clone())];
        all.extend_from_slice(args);
        let made = match c.special(n::__new__) {
            Some(f) => call(&unwrap_static(&f), &all, kw)?,
            None => {
                if args.len() != 3 {
                    return Err(type_error("type() takes 1 or 3 arguments"));
                }
                type_new(c, &args[0], &args[1], &args[2], kw)?
            }
        };
        if let Some(f) = c.special(n::__init__) {
            all[0] = made.clone();
            call(&f, &all, kw)?;
        }
        return Ok(made);
    }
    let made = if c.flags() & HAS_NEW != 0 {
        let mut all = vec![V::Class(c.clone())];
        all.extend_from_slice(args);
        let f = match c.special(n::__new__) {
            Some(f) => unwrap_static(&f),
            None => return Err(type_error("__new__ is gone")),
        };
        let made = call(&f, &all, kw)?;
        if !is_instance(&made, c) {
            return Ok(made);
        }
        made
    } else {
        new_object(c, args, kw)?
    };
    init_object(&made, args, kw)?;
    Ok(made)
}

fn unwrap_static(f: &V) -> V {
    match f {
        V::Static(inner) => (**inner).clone(),
        _ => f.clone(),
    }
}

pub fn init_object(made: &V, args: &[V], kw: &[Kw]) -> R<()> {
    let class = class_of(made);
    match class.special(n::__init__) {
        Some(f) => {
            let out = match &f {
                // functools.partialmethod and other objects that make the method with __get__
                V::Inst(_) => call(&bind_attr(&f, made)?, args, kw)?,
                _ => {
                    let mut all = Vec::with_capacity(args.len() + 1);
                    all.push(made.clone());
                    all.extend_from_slice(args);
                    call(&f, &all, kw)?
                }
            };
            match out {
                V::None => Ok(()),
                other => Err(type_error(&format!("__init__() should return None, not '{}'", type_name(&other)))),
            }
        }
        None => builtin_init(made, args, kw, class.flags() & HAS_NEW != 0),
    }
}

// object.__new__(c), list.__new__(c) and so on
pub fn new_object(c: &Class, args: &[V], kw: &[Kw]) -> R<V> {
    if let Some(V::Set(missing)) = c.own(n::__abstractmethods__) {
        if !missing.is_empty() {
            return Err(abstract_class(c, &missing));
        }
    } else if let Some(V::Frozen(missing)) = c.own(n::__abstractmethods__) {
        if !missing.is_empty() {
            return Err(abstract_class(c, &missing));
        }
    }
    let base = match c.layout() {
        k::OBJECT => V::None,
        id if builtin_is(id, k::BASE_EXCEPTION) => return Ok(new_exception(c, args)),
        k::LIST => V::List(List::new()),
        k::DICT => V::Dict(Dict::new()),
        k::SET => V::Set(Set::new()),
        k::BYTEARRAY => V::ByteArray(Rc::new(RefCell::new(Vec::new()))),
        k::DEFAULTDICT | k::ORDERED_DICT => construct_builtin(c.layout(), &[], &[])?,
        // builtin_init opens it.
        k::MODULE | k::STRING_IO | k::BYTES_IO | k::FILE => V::None,
        k::PROPERTY => construct_builtin(k::PROPERTY, &[], &[])?,
        id => construct_builtin(id, args, if c.special(n::__init__).is_some() { &[] } else { kw })?,
    };
    Ok(V::Inst(Instance::new(c, base)))
}

fn abstract_class(c: &Class, missing: &Set<V>) -> Exc {
    let mut names = Vec::new();
    for x in missing.items() {
        if let V::Str(s) = x {
            names.push(s);
        }
    }
    names.sort_by(|a, b| str_order(a, b).cmp(&0));
    let list: Vec<String> = names.iter().map(|s| format!("'{}'", s.as_str())).collect();
    type_error(&format!(
        "Can't instantiate abstract class {} without an implementation for abstract method{} {}", c.name().as_str(),
        if list.len() == 1 { "" } else { "s" }, list.join(", ")))
}

// object.__init__ and that of the other builtin classes
pub fn builtin_init(v: &V, args: &[V], kw: &[Kw], quiet: bool) -> R<()> {
    let i = match v {
        V::Inst(i) => i,
        _ => return Ok(()),
    };
    let class = i.class();
    if class.is_builtin(k::BASE_EXCEPTION) {
        if !args.is_empty() || i.get(n::args).is_none() {
            init_exception(i, args);
        }
        for (name, v) in kw.iter() {
            i.set(intern_str(name), v.clone());
        }
        return Ok(());
    }
    if class.is_builtin(k::MODULE) {
        let name = args.get(0).ok_or_else(|| type_error("module() missing required argument 'name' (pos 1)"))?;
        i.set(n::__name__, V::Str(str_of(name)?));
        i.set(n::__doc__, args.get(1).cloned().unwrap_or(V::None));
        for name in ["__package__", "__loader__", "__spec__"] {
            i.set(intern(name), V::None);
        }
        return Ok(());
    }
    let layout = class.layout();
    if matches!(layout, k::STRING_IO | k::BYTES_IO | k::FILE) {
        i.set_base(construct_builtin(layout, args, kw)?);
        return Ok(());
    }
    match i.base() {
        V::Property(_) => {
            let made = construct_builtin(k::PROPERTY, args, kw)?;
            i.set(n::__doc__, getattr(&made, n::__doc__)?);
            i.set_base(made);
        }
        V::List(l) => {
            if let Some(items) = args.get(0) {
                l.0.replace(collect(items)?);
            }
        }
        V::Dict(d) => if d.kind() == k::DEFAULTDICT {
            if let Some(factory) = args.get(0) {
                set_factory(&d, factory);
                update_dict(&d, &args[1..], kw)?;
            } else {
                update_dict(&d, args, kw)?;
            }
        } else {
            update_dict(&d, args, kw)?;
        },
        V::Set(s) => {
            if let Some(items) = args.get(0) {
                s.clear();
                for x in collect(items)? {
                    s.add(x)?;
                }
            }
        }
        V::None => {
            if (!args.is_empty() || !kw.is_empty()) && !quiet {
                return Err(type_error(&format!("{}() takes no arguments", class.name().as_str())));
            }
        }
        _ => {}
    }
    Ok(())
}

// Attributes

// What an attribute of a class becomes when an object asks for it
pub fn bind_attr(found: &V, v: &V) -> R<V> {
    match found {
        V::Func(f) if f.sig.flags & UNBOUND != 0 => Ok(found.clone()),
        V::Func(_) => Ok(V::Bound(Rc::new((found.clone(), v.clone())))),
        V::Property(p) => match &p.get {
            V::None => Err(raise(k::ATTRIBUTE_ERROR, "property has no getter")),
            get => call(get, &[v.clone()], &[]),
        },
        V::Static(f) => Ok((**f).clone()),
        V::ClassMethod(f) => Ok(V::Bound(Rc::new(((**f).clone(), V::Class(class_of(v)))))),
        V::Inst(_) | V::Obj(_) => match call_special(found, n::__get__, &[v.clone(), V::Class(class_of(v))])? {
            Some(out) => Ok(out),
            None => Ok(found.clone()),
        },
        _ => Ok(found.clone()),
    }
}

// The same for a class
fn bind_class_attr(found: &V, c: &Class) -> R<V> {
    match found {
        V::Static(f) => Ok((**f).clone()),
        V::ClassMethod(f) => match &**f {
            V::Property(p) => call(&p.get, &[V::Class(c.clone())], &[]),
            f => Ok(V::Bound(Rc::new((f.clone(), V::Class(c.clone()))))),
        },
        V::Inst(_) | V::Obj(_) => match call_special(found, n::__get__, &[V::None, V::Class(c.clone())])? {
            Some(out) => Ok(out),
            None => Ok(found.clone()),
        },
        _ => Ok(found.clone()),
    }
}

// Whether an attribute of a class comes before the object's own
fn is_data(found: &V) -> bool {
    match found {
        V::Property(_) => true,
        V::Inst(_) | V::Obj(_) => has_special(found, n::__set__),
        _ => false,
    }
}

#[inline]
pub fn getattr(v: &V, name: u32) -> R<V> {
    if let V::Inst(i) = v {
        let class = i.class.borrow();
        if class.flags() & HAS_GETATTRIBUTE == 0 {
            let found = class.lookup(name);
            match &found {
                None | Some(V::Func(_)) => if let Some(own) = i.get(name) {
                    return Ok(own);
                },
                Some(f) => if !is_data(f) {
                    if let Some(own) = i.get(name) {
                        return Ok(own);
                    }
                },
            }
            drop(class);
            return getattr_class(v, name, found);
        }
    }
    getattr_slow(v, name)
}

fn getattr_class(v: &V, name: u32, found: Option<V>) -> R<V> {
    let out = match &found {
        Some(found) => bind_attr(found, v),
        None => match own_special(v, name) {
            Some(out) => return Ok(out),
            None => Err(missing(v, name)),
        },
    };
    match out {
        Err(e) if class_of(v).flags() & HAS_GETATTR != 0 && e.is(k::ATTRIBUTE_ERROR) => {
            match call_special(v, n::__getattr__, &[V::Str(name_text(name))])? {
                Some(out) => Ok(out),
                None => Err(e),
            }
        }
        out => out,
    }
}

#[cold]
#[inline(never)]
fn missing(v: &V, name: u32) -> Exc {
    let e = match v {
        V::Class(c) => raise(k::ATTRIBUTE_ERROR, &format!(
            "type object '{}' has no attribute '{}'", c.name().as_str(), name_text(name).as_str())),
        V::Module(m) => raise(k::ATTRIBUTE_ERROR, &format!(
            "module '{}' has no attribute '{}'", m.name.as_str(), name_text(name).as_str())),
        _ => no_attribute(&type_name(v), name_text(name).as_str()),
    };
    if let V::Inst(i) = e.value() {
        i.set(n::name, V::Str(name_text(name)));
        i.set(intern("obj"), v.clone());
    }
    e
}

// Attributes that every object has
fn own_special(v: &V, name: u32) -> Option<V> {
    match name {
        n::__class__ => Some(V::Class(class_of(v))),
        n::__dict__ => match v {
            V::Inst(i) => Some(V::Dict(i.dict())),
            V::Obj(o) => {
                let out = Dict::new();
                for f in o.fields() {
                    if let Ok(Some(x)) = o.get(f) {
                        if out.set(V::Str(name_text(f)), x).is_err() {
                            return None;
                        }
                    }
                }
                Some(V::Dict(out))
            }
            _ => None,
        },
        n::fget | n::fset | n::fdel => match v {
            V::Inst(i) => match i.base() {
                base @ V::Property(_) => getattr(&base, name).ok(),
                _ => None,
            },
            _ => None,
        },
        n::__doc__ => Some(V::None),
        _ if class_of(v).is_builtin(k::MEMORYVIEW) => match v {
            V::Inst(i) => view_attr(i, name_text(name).as_str()).ok().flatten(),
            _ => None,
        },
        n::__cause__ | n::__context__ if is_exception(v) => Some(V::None),
        n::__traceback__ if is_exception(v) => Some(traceback()),
        n::__suppress_context__ if is_exception(v) => Some(V::Bool(false)),
        _ => None,
    }
}

fn attrs_dict(items: &Vec<(u32, V)>) -> Dict<V, V> {
    let out = Dict::new();
    for (name, v) in items.iter() {
        if out.set(V::Str(name_text(*name)), v.clone()).is_err() {
            break;
        }
    }
    out
}

#[inline(never)]
fn getattr_slow(v: &V, name: u32) -> R<V> {
    match v {
        V::Inst(_) => {
            // The class has __getattribute__.
            match call_special(v, n::__getattribute__, &[V::Str(name_text(name))]) {
                Ok(Some(out)) => Ok(out),
                Ok(None) => Err(missing(v, name)),
                Err(e) => {
                    if class_of(v).flags() & HAS_GETATTR != 0 && e.is(k::ATTRIBUTE_ERROR) {
                        if let Some(out) = call_special(v, n::__getattr__, &[V::Str(name_text(name))])? {
                            return Ok(out);
                        }
                    }
                    Err(e)
                }
            }
        }
        V::Obj(o) => {
            if let Some(own) = o.get(name)? {
                return Ok(own);
            }
            getattr_class(v, name, o.class().lookup(name))
        }
        V::Class(c) => class_attr(c, name),
        V::Module(m) => {
            if let Some(out) = m.get(name) {
                return Ok(out);
            }
            match name {
                n::__name__ => return Ok(V::Str(m.name.clone())),
                n::__dict__ => return Ok(V::Dict(m.namespace())),
                n::__class__ => return Ok(V::Class(builtin_class(k::MODULE))),
                _ => {}
            }
            match m.get(n::__getattr__) {
                Some(f) => call(&f, &[V::Str(name_text(name))], &[]),
                None => {
                    if m.name.is("builtins") {
                        if let Ok(found) = builtin(name_text(name).as_str()) {
                            return Ok(found);
                        }
                    }
                    Err(missing(v, name))
                }
            }
        }
        V::Super(s) => super_attr(&s.0, &s.1, name),
        V::Func(f) => {
            if let Some(out) = f.get(name) {
                return Ok(out);
            }
            match name {
                n::__name__ => Ok(V::Str(f.name())),
                n::__qualname__ => Ok(V::Str(f.qualname())),
                n::__module__ => Ok(V::Str(Str::new(if f.is_builtin() { "builtins" } else { "__main__" }))),
                n::__defaults__ => Ok(f.defaults()),
                n::__doc__ | n::__closure__ => Ok(V::None),
                n::__kwdefaults__ => f.kwdefaults(),
                n::__code__ if !f.is_builtin() => f.code_object(),
                n::__globals__ if !f.is_builtin() => {
                    let all = Dict::new();
                    let module = f.get(n::__module__).unwrap_or(V::Str(Str::new("__main__")));
                    all.set(V::Str(Str::new("__name__")), module)?;
                    Ok(V::Dict(all))
                }
                n::__type_params__ => Ok(tuple(Vec::new())),
                n::__annotations__ => Ok(V::Dict(Dict::new())),
                n::__dict__ => Ok(V::Dict(attrs_dict(&f.attrs.borrow().items().iter().filter(|(k, _)| !matches!(*k,
                    n::__name__ | n::__qualname__ | n::__doc__ | n::__module__ | n::__annotations__)).map(|x| x.clone()).collect()))),
                n::__class__ => Ok(V::Class(class_of(v))),
                n::__get__ => {
                    let f = v.clone();
                    Ok(native("__get__", Rc::new(move |args: &[V], _kw: &[Kw]| match args.get(0) {
                        Some(V::None) | None => Ok(f.clone()),
                        Some(obj) => Ok(V::Bound(Rc::new((f.clone(), obj.clone())))),
                    })))
                }
                n::__call__ => Ok(v.clone()),
                n::__reduce__ | n::__reduce_ex__ => {
                    let f = v.clone();
                    Ok(native("__reduce_ex__", Rc::new(move |_args: &[V], _kw: &[Kw]| reduce_plain(&f))))
                }
                _ => Err(missing(v, name)),
            }
        }
        V::Bound(b) => match name {
            n::__self__ => Ok(b.1.clone()),
            n::__func__ => Ok(b.0.clone()),
            n::__class__ => Ok(V::Class(class_of(v))),
            n::__call__ => Ok(v.clone()),
            n::__get__ => Err(missing(v, name)),
            _ => getattr(&b.0, name),
        },
        V::Property(p) => match name {
            n::fget => Ok(p.get.clone()),
            n::fset => Ok(p.set.clone()),
            n::fdel => Ok(p.del.clone()),
            n::__doc__ => {
                if let Some(text) = &*p.doc.borrow() {
                    return Ok(text.clone());
                }
                match &p.get {
                    V::None => Ok(V::None),
                    get => getattr(get, n::__doc__),
                }
            }
            n::__isabstractmethod__ => {
                for f in [&p.get, &p.set, &p.del] {
                    if let Some(yes) = getattr_or(f, name, None)? {
                        if truth(&yes)? {
                            return Ok(V::Bool(true));
                        }
                    }
                }
                Ok(V::Bool(false))
            }
            _ => builtin_attr(v, name),
        },
        V::Static(f) | V::ClassMethod(f) => match name {
            n::__func__ | n::__wrapped__ => Ok((**f).clone()),
            n::__class__ => Ok(V::Class(class_of(v))),
            _ => getattr(f, name),
        },
        _ => builtin_attr(v, name),
    }
}

fn builtin_attr(v: &V, name: u32) -> R<V> {
    if name == n::__class__ {
        return Ok(V::Class(class_of(v)));
    }
    if let V::File(f) = v {
        if let Some(out) = f.attr(name) {
            return Ok(out);
        }
    }
    if let Some(out) = builtin_data(v, name)? {
        return Ok(out);
    }
    match class_of(v).lookup(name) {
        Some(found) => bind_attr(&found, v),
        None => if name == n::__doc__ { Ok(V::None) } else { Err(missing(v, name)) },
    }
}

fn class_attr(c: &Class, name: u32) -> R<V> {
    let found = c.lookup(name);
    if let Some(meta) = c.meta() {
        if let Some(m) = meta.lookup(name) {
            if is_data(&m) || (found.is_none() && !matches!(&m, V::Func(f) if f.is_builtin())) {
                return bind_attr(&m, &V::Class(c.clone()));
            }
        }
    }
    match name {
        n::__name__ => return Ok(V::Str(c.name())),
        n::__qualname__ => return Ok(V::Str(c.qualname())),
        n::__module__ => return Ok(V::Str(c.module())),
        n::__mro__ => return Ok(tuple(c.mro().iter().map(|c| V::Class(c.clone())).collect())),
        n::__bases__ => return Ok(tuple(c.bases().iter().map(|c| V::Class(c.clone())).collect())),
        n::__class__ => return Ok(V::Class(class_of(&V::Class(c.clone())))),
        n::__dict__ => {
            let mut all = c.own_names();
            for (name, v) in all.iter_mut() {
                if let (V::Func(_), n::__new__) = (&*v, *name) {
                    *v = V::Static(Rc::new(v.clone()));
                } else if let (V::Func(_), n::__init_subclass__ | n::__class_getitem__) = (&*v, *name) {
                    *v = V::ClassMethod(Rc::new(v.clone()));
                }
            }
            for name in builtin_names(c.id()) {
                if let Some(f) = builtin_class_attr(c, name) {
                    all.push((name, f));
                }
            }
            // A slot is an attribute of each object.
            let slots = match c.own(n::__slots__) {
                Some(V::Str(s)) => vec![V::Str(s)],
                Some(V::Tuple(t)) => t.to_vec(),
                Some(V::List(l)) => l.items(),
                _ => Vec::new(),
            };
            for slot in slots.iter() {
                if let V::Str(text) = slot {
                    let name = intern(text.as_str());
                    if name != n::__dict__ && !text.is("__weakref__") && !all.iter().any(|(k, _)| *k == name) {
                        all.push((name, member(name)));
                    }
                }
            }
            return Ok(V::Dict(attrs_dict(&all)));
        }
        n::__doc__ => return Ok(match c.own(n::__doc__) {
            Some(v) => v,
            None => V::None,
        }),
        n::__annotations__ => return Ok(match c.own(n::__annotations__) {
            Some(v) => v,
            None => V::Dict(Dict::new()),
        }),
        n::__subclasses__ => {
            let c = c.clone();
            return Ok(native("__subclasses__", Rc::new(move |_args: &[V], _kw: &[Kw]| {
                Ok(V::List(List::of(c.subclasses().iter().map(|c| V::Class(c.clone())).collect())))
            })));
        }
        n::mro => {
            let c = c.clone();
            return Ok(native("mro", Rc::new(move |_args: &[V], _kw: &[Kw]| {
                Ok(V::List(List::of(c.mro().iter().map(|c| V::Class(c.clone())).collect())))
            })));
        }
        _ => {}
    }
    match found {
        Some(found) => bind_class_attr(&found, c),
        None => {
            if let Some(meta) = c.meta() {
                if let Some(f) = meta.special(n::__getattr__) {
                    return call(&f, &[V::Class(c.clone()), V::Str(name_text(name))], &[]);
                }
            }
            if name == n::__class_getitem__ && !c.is_program() {
                let c = c.clone();
                return Ok(native("__class_getitem__", Rc::new(move |args: &[V], _kw: &[Kw]| match args.first() {
                    Some(key) => getitem(&V::Class(c.clone()), key),
                    None => Err(type_error("__class_getitem__() takes exactly one argument (0 given)")),
                })));
            }
            Err(missing(&V::Class(c.clone()), name))
        }
    }
}

// super().name: looks above a class, in the order of the object's own class
fn super_attr(above: &Class, v: &V, name: u32) -> R<V> {
    let class = match v {
        V::Class(c) if c.is_a(above) => c.clone(),
        _ => class_of(v),
    };
    let from = match class.0.mro.borrow().iter().position(|c| c.same(above)) {
        Some(i) => i + 1,
        None => return Err(type_error("super(type, obj): obj must be an instance or subtype of type")),
    };
    if name == n::__class__ {
        return Ok(V::Class(builtin_class(k::SUPER)));
    }
    match class.look(name, from) {
        Some(found) => match v {
            V::Class(c) if c.is_a(above) => match &found {
                V::Func(_) if c.layout() != k::TYPE => Ok(found),
                V::Func(f) if f.is_builtin() && name == n::__new__ => Ok(found.clone()),
                _ => bind_class_attr(&found, c),
            },
            _ => match (&found, name) {
                (V::Static(f), _) => Ok((**f).clone()),
                (V::Func(_), n::__new__) => Ok(found),
                _ => bind_attr(&found, v),
            },
        },
        None => match own_special(v, name) {
            Some(out) => Ok(out),
            None => Err(raise(k::ATTRIBUTE_ERROR, &format!("'super' object has no attribute '{}'", name_text(name).as_str()))),
        },
    }
}

// getattr(v, name, default)
pub fn getattr_or(v: &V, name: u32, default: Option<V>) -> R<Option<V>> {
    match getattr(v, name) {
        Ok(out) => Ok(Some(out)),
        Err(e) => if e.is(k::ATTRIBUTE_ERROR) { Ok(default) } else { Err(e) },
    }
}

// getattr(v, name, default)
pub fn getattr_else(v: &V, name: u32, default: &V) -> R<V> {
    // Without making an exception, which takes longer than the rest
    if let V::Inst(i) = v {
        let class = i.class();
        if class.flags() & (HAS_GETATTR | HAS_GETATTRIBUTE) == 0 && class.lookup(name).is_none() {
            return Ok(match i.get(name) {
                Some(out) => out,
                None => match own_special(v, name) {
                    Some(out) => out,
                    None => default.clone(),
                },
            });
        }
    }
    match getattr_or(v, name, None)? {
        Some(out) => Ok(out),
        None => Ok(default.clone()),
    }
}

pub fn hasattr(v: &V, name: u32) -> R<bool> {
    // Without making an exception, which takes longer than the rest
    if let V::Inst(i) = v {
        let class = i.class();
        if class.flags() & (HAS_GETATTR | HAS_GETATTRIBUTE) == 0 {
            if i.get(name).is_some() {
                return Ok(true);
            }
            match class.lookup(name) {
                None => return Ok(own_special(v, name).is_some()),
                Some(V::Func(_)) => return Ok(true),
                _ => {}
            }
        }
    }
    Ok(getattr_or(v, name, None)?.is_some())
}

#[inline]
pub fn setattr(v: &V, name: u32, x: &V) -> R<()> {
    if let V::Inst(i) = v {
        let class = i.class.borrow();
        if class.flags() & HAS_SETATTR == 0 {
            let found = class.lookup(name);
            drop(class);
            match &found {
                None | Some(V::Func(_)) if name != n::__class__ && name != n::__dict__ => {
                    i.set(name, x.clone());
                    return Ok(());
                }
                _ => return set_checked(v, name, x),
            }
        }
    }
    setattr_slow(v, name, x)
}

// object.__setattr__(v, name, x)
pub fn set_checked(v: &V, name: u32, x: &V) -> R<()> {
    match class_of(v).lookup(name) {
        Some(V::Property(p)) => return match &p.set {
            V::None => Err(raise(k::ATTRIBUTE_ERROR, &format!(
                "property '{}' of '{}' object has no setter", name_text(name).as_str(), type_name(v)))),
            set => {
                call(set, &[v.clone(), x.clone()], &[])?;
                Ok(())
            }
        },
        Some(found) => if let V::Inst(_) | V::Obj(_) = &found {
            if call_special(&found, n::__set__, &[v.clone(), x.clone()])?.is_some() {
                return Ok(());
            }
        },
        None => {}
    }
    match v {
        V::Inst(i) => {
            match (name, x) {
                (n::__class__, V::Class(c)) => *i.class.borrow_mut() = c.clone(),
                (n::__dict__, V::Dict(d)) => {
                    i.set_dict(d);
                }
                _ => i.set(name, x.clone()),
            }
            Ok(())
        }
        V::Obj(o) => if o.set(name, x)? { Ok(()) } else { Err(missing(v, name)) },
        V::Class(c) => {
            if !c.is_program() {
                return Err(type_error(&format!(
                    "cannot set '{}' attribute of immutable type '{}'", name_text(name).as_str(), c.name().as_str())));
            }
            c.set(name, x.clone());
            Ok(())
        }
        _ => Err(missing(v, name)),
    }
}

#[inline(never)]
fn setattr_slow(v: &V, name: u32, x: &V) -> R<()> {
    match v {
        V::Inst(_) => {
            call_special(v, n::__setattr__, &[V::Str(name_text(name)), x.clone()])?;
            Ok(())
        }
        V::Obj(_) => set_checked(v, name, x),
        V::Class(c) => {
            if let Some(meta) = c.meta() {
                if meta.special(n::__setattr__).is_some() {
                    call_special(v, n::__setattr__, &[V::Str(name_text(name)), x.clone()])?;
                    return Ok(());
                }
            }
            set_checked(v, name, x)
        }
        V::Property(p) if name == n::__doc__ => {
            *p.doc.borrow_mut() = Some(x.clone());
            Ok(())
        }
        V::Module(m) => {
            m.set(name, x)
        }
        V::File(f) if name == n::name => {
            f.rename(x.clone());
            Ok(())
        }
        V::File(f) if builtin_data(v, name)?.is_none() => {
            f.set_attr(name, x);
            Ok(())
        }
        V::Dict(d) if name == n::default_factory && d.kind() == k::DEFAULTDICT => {
            if !matches!(x, V::None) && matches!(crate::builtins::b_callable(&[x.clone()], &[])?, V::Bool(false)) {
                return Err(raise(k::TYPE_ERROR, "first argument must be callable or None"));
            }
            crate::dict::set_factory(d, x);
            Ok(())
        }
        V::Func(f) => {
            if name == n::__defaults__ {
                *f.defaults.borrow_mut() = if matches!(x, V::None) { Vec::new() } else { collect(x)? };
                return Ok(());
            }
            let old = f.attrs.borrow_mut().set(name, x.clone());
            drop(old);
            Ok(())
        }
        _ => {
            if class_of(v).lookup(name).is_some() || builtin_data(v, name)?.is_some() {
                return Err(raise(k::ATTRIBUTE_ERROR, &format!(
                    "'{}' object attribute '{}' is read-only", type_name(v), name_text(name).as_str())));
            }
            Err(raise(k::ATTRIBUTE_ERROR, &format!(
                "'{}' object has no attribute '{}' and no __dict__ for setting new attributes", type_name(v), name_text(name).as_str())))
        }
    }
}

pub fn delattr(v: &V, name: u32) -> R<()> {
    if class_of(v).special(n::__delattr__).is_some() {
        call_special(v, n::__delattr__, &[V::Str(name_text(name))])?;
        return Ok(());
    }
    delete_checked(v, name)
}

pub fn delete_checked(v: &V, name: u32) -> R<()> {
    match class_of(v).lookup(name) {
        Some(V::Property(p)) => return match &p.del {
            V::None => Err(raise(k::ATTRIBUTE_ERROR, &format!(
                "property '{}' of '{}' object has no deleter", name_text(name).as_str(), type_name(v)))),
            del => {
                call(del, &[v.clone()], &[])?;
                Ok(())
            }
        },
        Some(found) => if let V::Inst(_) | V::Obj(_) = &found {
            if call_special(&found, n::__delete__, &[v.clone()])?.is_some() {
                return Ok(());
            }
        },
        None => {}
    }
    let gone = match v {
        V::Inst(i) => i.take(name).is_some(),
        V::Class(c) => c.unset(name),
        V::Module(m) => m.unset(name),
        V::Func(f) => f.attrs.borrow_mut().take(name).is_some(),
        _ => false,
    };
    if gone { Ok(()) } else { Err(missing(v, name)) }
}

// v.name(...): `all` starts with v.
#[inline]
pub fn call_method(name: u32, all: &[V], kw: &[Kw]) -> R<V> {
    let v = &all[0];
    match v {
        V::Inst(i) => {
            let class = i.class.borrow();
            if class.flags() & HAS_GETATTRIBUTE == 0 {
                if let Some(V::Func(f)) = class.lookup(name) {
                    drop(class);
                    if f.sig.flags & UNBOUND == 0 && i.get(name).is_none() {
                        return f.call(all, kw);
                    }
                }
            }
        }
        V::Obj(o) => {
            if is_deep() {
                return Err(too_deep());
            }
            if let Some(out) = o.call(name, all, kw)? {
                return Ok(out);
            }
        }
        V::Module(m) => {
            if let Some(f) = m.get(name) {
                return call(&f, &all[1..], kw);
            }
        }
        V::Class(_) | V::Super(_) | V::Func(_) | V::Bound(_) => {}
        _ => if let Some(out) = builtin_method(class_id(v), name, all, kw)? {
            return Ok(out);
        },
    }
    call(&getattr(v, name)?, &all[1..], kw)
}

// Calls a special method, if the object's class has one that the program wrote.
pub fn call_special(v: &V, name: u32, args: &[V]) -> R<Option<V>> {
    let class = match v {
        V::Inst(i) => i.class(),
        V::Obj(o) => {
            if is_deep() {
                return Err(too_deep());
            }
            let out = match args.len() {
                0 => o.call(name, std::slice::from_ref(v), &[])?,
                1 => o.call(name, &[v.clone(), args[0].clone()], &[])?,
                _ => {
                    let mut all = Vec::with_capacity(args.len() + 1);
                    all.push(v.clone());
                    all.extend_from_slice(args);
                    o.call(name, &all, &[])?
                }
            };
            if out.is_some() {
                return Ok(out);
            }
            o.class()
        }
        V::Class(c) => match c.meta() {
            Some(m) => m.clone(),
            None => return Ok(None),
        },
        _ => return Ok(None),
    };
    match class.special(name) {
        Some(V::Func(f)) => {
            let mut all = Vec::with_capacity(args.len() + 1);
            all.push(v.clone());
            all.extend_from_slice(args);
            Ok(Some(f.call(&all, &[])?))
        }
        Some(found) => Ok(Some(call(&bind_attr(&found, v)?, args, &[])?)),
        None => Ok(None),
    }
}

pub fn has_special(v: &V, name: u32) -> bool {
    match v {
        V::Obj(o) if o.as_array().is_some() => class_of(v).lookup(name).is_some(),
        V::Inst(_) | V::Obj(_) => class_of(v).special(name).is_some(),
        V::Class(c) => match c.meta() {
            Some(m) => m.special(name).is_some(),
            None => false,
        },
        _ => false,
    }
}

// isinstance()

pub fn is_instance(v: &V, c: &Class) -> bool {
    match v {
        V::Inst(i) => {
            let own = i.class.borrow();
            own.same(c) || own.is_a(c)
        }
        V::Obj(o) => o.class().is_a(c),
        V::Class(_) => class_of(v).is_a(c),
        _ => !c.is_program() && builtin_is(class_id(v), c.id()),
    }
}

pub fn isinstance(v: &V, class: &V) -> R<bool> {
    match class {
        V::Class(c) => {
            if let Some(meta) = c.meta() {
                if let Some(f) = meta.special(n::__instancecheck__) {
                    if class_of(v).same(c) {
                        return Ok(true);
                    }
                    return truth(&call(&f, &[class.clone(), v.clone()], &[])?);
                }
            }
            Ok(is_instance(v, c))
        }
        V::Tuple(items) => {
            for c in items.iter() {
                if isinstance(v, c)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        V::None => Ok(matches!(v, V::None)),
        _ => match call_special(class, n::__instancecheck__, &[v.clone()])? {
            Some(out) => truth(&out),
            None => Err(type_error("isinstance() arg 2 must be a type, a tuple of types, or a union")),
        },
    }
}

pub fn issubclass(v: &V, class: &V) -> R<bool> {
    let own = match v {
        V::Class(c) => c,
        _ => return Err(type_error("issubclass() arg 1 must be a class")),
    };
    match class {
        V::Class(c) => {
            if let Some(meta) = c.meta() {
                if let Some(f) = meta.special(n::__subclasscheck__) {
                    return truth(&call(&f, &[class.clone(), v.clone()], &[])?);
                }
            }
            Ok(own.is_a(c))
        }
        V::Tuple(items) => {
            for c in items.iter() {
                if issubclass(v, c)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        _ => match call_special(class, n::__subclasscheck__, &[v.clone()])? {
            Some(out) => truth(&out),
            None => Err(type_error("issubclass() arg 2 must be a class, a tuple of classes, or a union")),
        },
    }
}

pub fn module(name: &str, attrs: Vec<(u32, V)>) -> V {
    V::Module(Rc::new(Module { name: Str::new(name), attrs: RefCell::new(Names::of(attrs)), names: Vec::new(), live: None, dict: RefCell::new(None) }))
}

// The names that dir() gives
pub fn dir(v: &V) -> R<V> {
    let mut names: Vec<Str> = Vec::new();
    let mut add = |name: u32| {
        let text = name_text(name);
        if !names.iter().any(|s| s.same(&text)) {
            names.push(text);
        }
    };
    match v {
        V::Inst(i) => for (name, _) in i.items().iter() {
            add(*name);
        },
        V::Obj(o) => for name in o.fields() {
            add(name);
        },
        V::Module(m) => for (name, _) in m.items().iter() {
            add(*name);
        },
        _ => {}
    }
    let class = match v {
        V::Class(c) => c.clone(),
        _ => class_of(v),
    };
    if !matches!(v, V::Module(_)) {
        for c in class.mro().iter() {
            for (name, _) in c.own_names().iter() {
                add(*name);
            }
            for name in builtin_names(c.id()) {
                add(name);
            }
        }
    }
    names.sort_by(|a, b| str_order(a, b).cmp(&0));
    Ok(V::List(List::of(names.iter().map(|s| V::Str(s.clone())).collect())))
}

// A variable that functions share
pub struct Cellv<T>(Rc<RefCell<Option<T>>>);

impl<T> Clone for Cellv<T> {
    fn clone(&self) -> Cellv<T> {
        Cellv(self.0.clone())
    }
}

impl<T: Clone> Cellv<T> {
    pub fn new(v: Option<T>) -> Cellv<T> {
        Cellv(Rc::new(RefCell::new(v)))
    }

    #[inline]
    pub fn get(&self, name: &str) -> R<T> {
        match &*self.0.borrow() {
            Some(v) => Ok(v.clone()),
            None => Err(raise(k::NAME_ERROR, &format!(
                "cannot access free variable '{}' where it is not associated with a value in enclosing scope", name))),
        }
    }

    #[inline]
    pub fn set(&self, v: T) {
        let old = self.0.replace(Some(v));
        drop(old);
    }

    pub fn clear(&self) {
        let old = self.0.replace(None);
        drop(old);
    }
}

// What a class has for a name in __slots__: it reads and writes the attribute of an object.
fn member(name: u32) -> V {
    let own = |args: &[V]| -> R<V> {
        match args.first() {
            Some(V::Inst(i)) => Ok(V::Inst(i.clone())),
            _ => Err(type_error("descriptor needs an object")),
        }
    };
    let get: Native = Rc::new(move |args: &[V], _: &[Kw]| match own(args)? {
        V::Inst(i) => match i.get(name) {
            Some(v) => Ok(v),
            None => Err(raise(k::ATTRIBUTE_ERROR, name_text(name).as_str())),
        },
        _ => Ok(V::None),
    });
    let set: Native = Rc::new(move |args: &[V], _: &[Kw]| {
        if let (V::Inst(i), Some(v)) = (own(args)?, args.get(1)) {
            i.set(name, v.clone());
        }
        Ok(V::None)
    });
    let del: Native = Rc::new(move |args: &[V], _: &[Kw]| {
        if let V::Inst(i) = own(args)? {
            if i.take(name).is_none() {
                return Err(raise(k::ATTRIBUTE_ERROR, name_text(name).as_str()));
            }
        }
        Ok(V::None)
    });
    V::Property(Rc::new(Property {
        get: native("__get__", get), set: native("__set__", set), del: native("__delete__", del), doc: RefCell::new(None),
    }))
}
