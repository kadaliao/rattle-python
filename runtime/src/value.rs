// Values whose type is only known at run time, and what every type of value can do.

use crate::*;
use std::cell::RefCell;
use std::rc::Rc;

pub type Kw = (Str, V);
pub type Native = Rc<dyn Fn(&[V], &[Kw]) -> R<V>>;

#[derive(Clone)]
pub enum V {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Str),
    // An int with more than 64 bits
    Big(Rc<Big>),
    Complex(Rc<(f64, f64)>),
    Bytes(Rc<Vec<u8>>),
    ByteArray(Rc<RefCell<Vec<u8>>>),
    Tuple(Packed<V>),
    List(List<V>),
    Dict(Dict<V, V>),
    Set(Set<V>),
    Frozen(Set<V>),
    Deque(Rc<Deque>),
    Range(Rc<Range>),
    Slice(Rc<(V, V, V)>),
    // dict.keys(), .values() and .items()
    View(Rc<(char, Dict<V, V>)>),
    Func(Rc<Func>),
    // A method with its object
    Bound(Rc<(V, V)>),
    Class(Class),
    // An object of a class that keeps its attributes by name
    Inst(Rc<Instance>),
    // An object of a class whose attributes are fields of a struct in the program
    Obj(Rc<dyn Object>),
    Iter(Iter<V>),
    Module(Rc<Module>),
    Property(Rc<Property>),
    Static(Rc<V>),
    ClassMethod(Rc<V>),
    // super(): the class to look above, and the object
    Super(Rc<(Class, V)>),
    File(File),
    NotImplemented,
    Ellipsis,
}

pub struct Module {
    pub name: Str,
    // What the program's own names don't cover
    pub attrs: RefCell<Names>,
    pub names: Vec<u32>,
    // Reads one of the names, or writes it if there is a new value; None if it isn't set, or can't be.
    pub live: Option<Rc<dyn Fn(u32, Option<&V>) -> R<Option<V>>>>,
    // Once the program asks for __dict__, what holds the names that `attrs` held
    pub dict: RefCell<Option<Dict<V, V>>>,
}

impl Module {
    pub fn get(&self, name: u32) -> Option<V> {
        let all = self.dict.borrow().clone();
        if let Some(all) = all {
            // The program's own names are in the dict as they were when it was made.
            if let Some(live) = &self.live {
                if let Ok(Some(v)) = live(name, None) {
                    return Some(v);
                }
            }
            return all.find(&V::Str(name_text(name))).ok().flatten();
        }
        if let Some(v) = self.attrs.borrow().get(name) {
            return Some(v.clone());
        }
        if let Some(live) = &self.live {
            if let Ok(out) = live(name, None) {
                return out;
            }
        }
        None
    }

    pub fn set(&self, name: u32, v: &V) -> R<()> {
        if let Some(live) = &self.live {
            if live(name, Some(v))?.is_some() {
                return Ok(());
            }
        }
        let all = self.dict.borrow().clone();
        if let Some(all) = all {
            return all.set(V::Str(name_text(name)), v.clone());
        }
        let old = self.attrs.borrow_mut().set(name, v.clone());
        drop(old);
        Ok(())
    }

    // Takes a name away; whether it had it
    pub fn unset(&self, name: u32) -> bool {
        let all = self.dict.borrow().clone();
        match all {
            Some(all) => matches!(all.take(&V::Str(name_text(name))), Ok(Some(_))),
            None => self.attrs.borrow_mut().take(name).is_some(),
        }
    }

    pub fn items(&self) -> Vec<(u32, V)> {
        let mut out = Vec::new();
        for name in self.names.iter() {
            if let Some(v) = self.get(*name) {
                out.push((*name, v));
            }
        }
        let all = self.dict.borrow().clone();
        if let Some(all) = all {
            for (k, v) in all.pairs() {
                if let V::Str(s) = &k {
                    let name = intern(s.as_str());
                    if !self.names.contains(&name) {
                        out.push((name, v));
                    }
                }
            }
            return out;
        }
        for (name, v) in self.attrs.borrow().items().iter() {
            if !self.names.contains(name) {
                out.push((*name, v.clone()));
            }
        }
        out
    }

    // __dict__, which from now on holds the names that aren't the program's own
    pub fn namespace(&self) -> Dict<V, V> {
        if let Some(all) = &*self.dict.borrow() {
            return all.clone();
        }
        let all = Dict::new();
        // What every module has
        drop(all.set(V::Str(Str::new("__name__")), V::Str(self.name.clone())));
        for name in ["__doc__", "__package__", "__loader__", "__spec__"] {
            drop(all.set(V::Str(Str::new(name)), V::None));
        }
        if self.name.is("builtins") {
            for name in builtins_module_names() {
                if let Ok(v) = builtin(name) {
                    drop(all.set(V::Str(Str::new(name)), v));
                }
            }
        }
        for (name, v) in self.items() {
            drop(all.set(V::Str(name_text(name)), v));
        }
        let old = std::mem::replace(&mut *self.attrs.borrow_mut(), Names::of(Vec::new()));
        drop(old);
        *self.dict.borrow_mut() = Some(all.clone());
        all
    }
}

pub struct Property {
    pub get: V,
    pub set: V,
    pub del: V,
    pub doc: RefCell<Option<V>>,
    // The name that it has in its class
    pub name: RefCell<Option<V>>,
    // What it is, for a name of `__slots__`
    pub slot: Option<Slot>,
}

// The place for an attribute in the objects of a class
pub struct Slot {
    pub name: u32,
    pub class: Str,
}

// The objects of the program's own structs
pub trait Object: 'static {
    fn class(&self) -> Class;
    fn address(&self) -> usize;
    fn get(&self, name: u32) -> R<Option<V>>;
    // Whether the class has such a field
    fn set(&self, name: u32, v: &V) -> R<bool>;
    // `all` starts with the object itself.
    fn call(&self, name: u32, all: &[&V], kw: &[Kw]) -> R<Option<V>>;
    // Leaves the object where Typed::cast finds it.
    fn give(&self);
    // The names of its fields, for dir() and the like
    fn fields(&self) -> Vec<u32>;
    // A new object of the class, without attributes
    fn blank(&self) -> Option<V> {
        None
    }
    // What gives the object as long as it is there, and the weak references to it, if its class keeps them
    fn weak(&self) -> Option<Up> {
        None
    }
    fn watch(&self) -> Option<&Watch> {
        None
    }
    fn as_array(&self) -> Option<&Array> {
        None
    }
    fn as_view(&self) -> Option<&View> {
        None
    }
    // What an object of the module `decimal` is: a number, a context, or the flags or traps of one
    fn decimal(&self) -> Option<&Dec> {
        None
    }
    fn fraction(&self) -> Option<&Frac> {
        None
    }
    fn context(&self) -> Option<&Ctx> {
        None
    }
    fn signals(&self) -> Option<u32> {
        None
    }
    fn set_signals(&self, _bits: u32) {}
}

pub trait Typed: Object + Sized {
    fn cast(v: &Rc<dyn Object>) -> Option<Rc<Self>>;
    fn repr_of(me: &Rc<Self>, out: &mut String) -> R<()>;
    fn show_of(me: &Rc<Self>, out: &mut String) -> R<()>;
    fn equal_of(me: &Rc<Self>, other: &Rc<Self>) -> R<bool>;
    fn less_of(me: &Rc<Self>, other: &Rc<Self>) -> R<bool>;
    fn hash_of(me: &Rc<Self>) -> R<i64>;
    fn truth_of(me: &Rc<Self>) -> R<bool>;
}

pub fn address<T>(p: &T) -> usize {
    p as *const T as usize
}

pub trait Value: Clone + 'static {
    fn to_v(&self) -> V;
    // The same for a value that nothing else needs, whose parts need no copies then
    #[inline]
    fn into_v(self) -> V {
        self.to_v()
    }
    fn from_v(v: &V) -> R<Self>;
    fn repr(&self, out: &mut String) -> R<()>;
    fn show(&self, out: &mut String) -> R<()> {
        self.repr(out)
    }
    // str()
    fn to_text(&self) -> R<Str> {
        let mut out = String::new();
        self.show(&mut out)?;
        Ok(Str::from(out))
    }
    fn equal(&self, other: &Self) -> R<bool>;
    fn less(&self, other: &Self) -> R<bool>;
    // As CPython's hash(), so that sets have the same order
    fn hash(&self) -> R<i64>;
    fn truth(&self) -> R<bool>;
    // Whether comparing and hashing never runs code of the program
    fn is_plain() -> bool {
        false
    }
    // Whether comparing this value may run code of the program
    #[inline]
    fn runs(&self) -> bool {
        !Self::is_plain()
    }
    // Whether both are the same object, as `is` says
    fn is(&self, other: &Self) -> bool {
        matches!(self.equal(other), Ok(true))
    }
    // Whether both are equal, or None if finding that out may run code of the program
    #[inline]
    fn equal_at_once(&self, other: &Self) -> Option<bool> {
        if self.runs() || other.runs() { None } else { self.equal(other).ok() }
    }
    fn sort(items: Vec<Self>, reverse: bool) -> R<Vec<Self>> {
        merge_sort(items, reverse)
    }
    // For dicts, whose order doesn't depend on it
    #[inline]
    fn slot_hash(&self) -> R<u64> {
        Ok(mix(self.hash()? as u64))
    }
    // Containers of dynamic values are the same as dynamic ones, and those of others get copied.
    // Dicts always are here, so the compiler itself turns a dict of dynamic values into a value.
    fn list_to_v(l: &List<Self>) -> V {
        V::List(List::of(l.0.borrow().iter().map(|x| x.to_v()).collect()))
    }
    fn list_from_v(v: &V) -> R<List<Self>> {
        let mut out = Vec::new();
        for x in collect(v)? {
            out.push(Self::from_v(&x)?);
        }
        Ok(List::of(out))
    }
    fn set_to_v(s: &Set<Self>) -> V {
        match s.mapped(&|x| Ok(x.to_v())) {
            Ok(set) => V::Set(set),
            Err(_) => V::Set(Set::new()),
        }
    }
    fn set_from_v(v: &V) -> R<Set<Self>> {
        let out = Set::new();
        for x in collect(v)? {
            out.add(Self::from_v(&x)?)?;
        }
        Ok(out)
    }
    fn iter_to_v(it: &Iter<Self>) -> V {
        V::Iter(Iter(Rc::new(ToV(it.clone()))))
    }
    fn iter_from_v(v: &V) -> R<Iter<Self>> {
        match iter(v)? {
            V::Iter(it) => Ok(Iter::new(FromV(it, std::marker::PhantomData))),
            other => Ok(Iter::new(FromV(Iter::new(each(&other)?), std::marker::PhantomData))),
        }
    }
}

#[cold]
#[inline(never)]
pub fn bad_type(want: &str, got: &V) -> Exc {
    raise(k::SYSTEM_ERROR, &format!("the compiled program expected {}, not {}", want, type_name(got)))
}

pub fn no_order(op: &str, a: &str, b: &str) -> Exc {
    type_error(&format!("'{}' not supported between instances of '{}' and '{}'", op, a, b))
}

pub fn unhashable(name: &str) -> Exc {
    type_error(&format!("unhashable type: '{}'", name))
}

impl Value for V {
    #[inline]
    fn to_v(&self) -> V {
        self.clone()
    }
    #[inline]
    fn into_v(self) -> V {
        self
    }
    #[inline]
    fn from_v(v: &V) -> R<V> {
        Ok(v.clone())
    }
    fn repr(&self, out: &mut String) -> R<()> {
        repr_v(self, out)
    }
    fn show(&self, out: &mut String) -> R<()> {
        show_v(self, out)
    }
    fn to_text(&self) -> R<Str> {
        str_of(self)
    }
    fn equal(&self, other: &V) -> R<bool> {
        eq(self, other)
    }
    fn less(&self, other: &V) -> R<bool> {
        lt(self, other)
    }
    fn hash(&self) -> R<i64> {
        hash_v(self)
    }
    fn truth(&self) -> R<bool> {
        truth(self)
    }
    #[inline]
    fn runs(&self) -> bool {
        match self {
            V::Inst(i) => !i.is_plainly_equal(),
            V::Obj(_) | V::Class(_) => true,
            V::Tuple(items) => items.iter().any(|x| x.runs()),
            V::Frozen(items) => items.items().iter().any(|x| x.runs()),
            _ => false,
        }
    }
    fn is(&self, other: &V) -> bool {
        same(self, other)
    }
    #[inline]
    fn equal_at_once(&self, other: &V) -> Option<bool> {
        match (self, other) {
            (V::Int(x), V::Int(y)) => Some(*x == *y),
            (V::Str(x), V::Str(y)) => Some(x.same(y)),
            (V::None, V::None) => Some(true),
            (V::Float(x), V::Float(y)) => Some(*x == *y),
            (V::Inst(x), V::Inst(y)) => x.equal_at_once(y),
            (V::Tuple(x), V::Tuple(y)) => if x.same(y) { Some(true) } else if x.differs(y) { Some(false) } else { equal_items_at_once(x, y) },
            _ => if self.runs() || other.runs() { None } else { eq(self, other).ok() },
        }
    }
    #[inline]
    fn slot_hash(&self) -> R<u64> {
        match self {
            V::Str(s) => s.slot_hash(),
            V::Int(i) => i.slot_hash(),
            _ => Ok(mix(hash_v(self)? as u64)),
        }
    }
    fn list_to_v(l: &List<V>) -> V {
        V::List(l.clone())
    }
    fn list_from_v(v: &V) -> R<List<V>> {
        match v {
            V::List(l) => Ok(l.clone()),
            _ => Err(bad_type("a list", v)),
        }
    }
    fn set_to_v(s: &Set<V>) -> V {
        V::Set(s.clone())
    }
    fn set_from_v(v: &V) -> R<Set<V>> {
        match v {
            V::Set(s) => Ok(s.clone()),
            _ => Err(bad_type("a set", v)),
        }
    }
    fn iter_to_v(it: &Iter<V>) -> V {
        V::Iter(it.clone())
    }
    fn iter_from_v(v: &V) -> R<Iter<V>> {
        match iter(v)? {
            V::Iter(it) => Ok(it),
            other => Ok(Iter::new(each(&other)?)),
        }
    }
}

impl Value for () {
    fn to_v(&self) -> V {
        V::None
    }
    fn from_v(_v: &V) -> R<()> {
        Ok(())
    }
    fn repr(&self, out: &mut String) -> R<()> {
        out.push_str("None");
        Ok(())
    }
    fn equal(&self, _other: &()) -> R<bool> {
        Ok(true)
    }
    fn less(&self, _other: &()) -> R<bool> {
        Err(no_order("<", "NoneType", "NoneType"))
    }
    fn hash(&self) -> R<i64> {
        Ok(NONE_HASH)
    }
    fn truth(&self) -> R<bool> {
        Ok(false)
    }
}

pub const NONE_HASH: i64 = 0xfca8_6420;

impl Value for bool {
    #[inline]
    fn to_v(&self) -> V {
        V::Bool(*self)
    }
    #[inline]
    fn from_v(v: &V) -> R<bool> {
        match v {
            V::Bool(b) => Ok(*b),
            _ => Err(bad_type("a bool", v)),
        }
    }
    fn repr(&self, out: &mut String) -> R<()> {
        out.push_str(if *self { "True" } else { "False" });
        Ok(())
    }
    fn equal(&self, other: &bool) -> R<bool> {
        Ok(*self == *other)
    }
    fn less(&self, other: &bool) -> R<bool> {
        Ok(!*self && *other)
    }
    fn hash(&self) -> R<i64> {
        Ok(*self as i64)
    }
    #[inline]
    fn truth(&self) -> R<bool> {
        Ok(*self)
    }
    fn is_plain() -> bool {
        true
    }
}

impl Value for i64 {
    #[inline]
    fn to_v(&self) -> V {
        V::Int(*self)
    }
    #[inline]
    fn from_v(v: &V) -> R<i64> {
        match v {
            V::Int(i) => Ok(*i),
            V::Big(_) => Err(too_big()),
            _ => Err(bad_type("an int", v)),
        }
    }
    fn repr(&self, out: &mut String) -> R<()> {
        out.push_str(int_text(*self).as_str());
        Ok(())
    }
    #[inline]
    fn equal(&self, other: &i64) -> R<bool> {
        Ok(*self == *other)
    }
    #[inline]
    fn less(&self, other: &i64) -> R<bool> {
        Ok(*self < *other)
    }
    #[inline]
    fn hash(&self) -> R<i64> {
        Ok(hash_int(*self))
    }
    #[inline]
    fn truth(&self) -> R<bool> {
        Ok(*self != 0)
    }
    fn sort(mut items: Vec<i64>, reverse: bool) -> R<Vec<i64>> {
        items.sort_unstable();
        if reverse {
            items.reverse();
        }
        Ok(items)
    }
    fn is_plain() -> bool {
        true
    }
}

impl Value for f64 {
    #[inline]
    fn to_v(&self) -> V {
        V::Float(*self)
    }
    #[inline]
    fn from_v(v: &V) -> R<f64> {
        match v {
            V::Float(x) => Ok(*x),
            _ => Err(bad_type("a float", v)),
        }
    }
    fn repr(&self, out: &mut String) -> R<()> {
        out.push_str(&float_text(*self));
        Ok(())
    }
    #[inline]
    fn equal(&self, other: &f64) -> R<bool> {
        Ok(*self == *other)
    }
    #[inline]
    fn less(&self, other: &f64) -> R<bool> {
        Ok(*self < *other)
    }
    fn hash(&self) -> R<i64> {
        Ok(hash_float(*self))
    }
    #[inline]
    fn truth(&self) -> R<bool> {
        Ok(*self != 0.0)
    }
    fn is_plain() -> bool {
        true
    }
}

impl Value for Num {
    #[inline]
    fn to_v(&self) -> V {
        match self {
            Num::I(i) => V::Int(*i),
            Num::F(x) => V::Float(*x),
        }
    }
    fn from_v(v: &V) -> R<Num> {
        match v {
            V::Int(i) => Ok(Num::I(*i)),
            V::Float(x) => Ok(Num::F(*x)),
            V::Big(_) => Err(too_big()),
            _ => Err(bad_type("a number", v)),
        }
    }
    fn repr(&self, out: &mut String) -> R<()> {
        match self {
            Num::I(i) => i.repr(out),
            Num::F(x) => x.repr(out),
        }
    }
    fn equal(&self, other: &Num) -> R<bool> {
        Ok(num_order(*self, *other) == 0.0)
    }
    fn less(&self, other: &Num) -> R<bool> {
        Ok(num_order(*self, *other) < 0.0)
    }
    fn hash(&self) -> R<i64> {
        match self {
            Num::I(i) => Ok(hash_int(*i)),
            Num::F(x) => Ok(hash_float(*x)),
        }
    }
    fn truth(&self) -> R<bool> {
        Ok(match self {
            Num::I(i) => *i != 0,
            Num::F(x) => *x != 0.0,
        })
    }
    fn is_plain() -> bool {
        true
    }
}

impl<T: Value> Value for Option<T> {
    fn to_v(&self) -> V {
        match self {
            Some(v) => v.to_v(),
            None => V::None,
        }
    }
    #[inline]
    fn into_v(self) -> V {
        match self {
            Some(v) => v.into_v(),
            None => V::None,
        }
    }
    fn from_v(v: &V) -> R<Option<T>> {
        match v {
            V::None => Ok(None),
            _ => Ok(Some(T::from_v(v)?)),
        }
    }
    fn repr(&self, out: &mut String) -> R<()> {
        match self {
            Some(v) => v.repr(out),
            None => ().repr(out),
        }
    }
    fn show(&self, out: &mut String) -> R<()> {
        match self {
            Some(v) => v.show(out),
            None => ().repr(out),
        }
    }
    fn equal(&self, other: &Option<T>) -> R<bool> {
        match (self, other) {
            (Some(a), Some(b)) => a.equal(b),
            (None, None) => Ok(true),
            _ => Ok(false),
        }
    }
    fn less(&self, other: &Option<T>) -> R<bool> {
        match (self, other) {
            (Some(a), Some(b)) => a.less(b),
            _ => Err(no_order("<", &type_name(&self.to_v()), &type_name(&other.to_v()))),
        }
    }
    fn hash(&self) -> R<i64> {
        match self {
            Some(v) => v.hash(),
            None => Ok(NONE_HASH),
        }
    }
    fn truth(&self) -> R<bool> {
        match self {
            Some(v) => v.truth(),
            None => Ok(false),
        }
    }
    fn is_plain() -> bool {
        T::is_plain()
    }
    fn runs(&self) -> bool {
        match self {
            Some(v) => v.runs(),
            None => false,
        }
    }
    fn is(&self, other: &Option<T>) -> bool {
        match (self, other) {
            (Some(a), Some(b)) => a.is(b),
            (None, None) => true,
            _ => false,
        }
    }
    fn equal_at_once(&self, other: &Option<T>) -> Option<bool> {
        match (self, other) {
            (Some(a), Some(b)) => a.equal_at_once(b),
            (None, None) => Some(true),
            _ => Some(false),
        }
    }
}

impl<T: Typed> Value for Rc<T> {
    fn to_v(&self) -> V {
        V::Obj(self.clone())
    }
    #[inline]
    fn into_v(self) -> V {
        V::Obj(self)
    }
    fn from_v(v: &V) -> R<Rc<T>> {
        if let V::Obj(o) = v {
            if let Some(found) = T::cast(o) {
                return Ok(found);
            }
        }
        Err(bad_type("an object of another class", v))
    }
    fn repr(&self, out: &mut String) -> R<()> {
        T::repr_of(self, out)
    }
    fn show(&self, out: &mut String) -> R<()> {
        T::show_of(self, out)
    }
    fn equal(&self, other: &Rc<T>) -> R<bool> {
        T::equal_of(self, other)
    }
    fn less(&self, other: &Rc<T>) -> R<bool> {
        T::less_of(self, other)
    }
    fn hash(&self) -> R<i64> {
        T::hash_of(self)
    }
    fn truth(&self) -> R<bool> {
        T::truth_of(self)
    }
    fn is(&self, other: &Rc<T>) -> bool {
        Rc::ptr_eq(self, other)
    }
}

const PRIME_1: u64 = 11400714785074694791;
const PRIME_2: u64 = 14029467366897019727;
const PRIME_5: u64 = 2870177450012600261;

// The hash of a tuple, from those of its items
pub struct TupleHash(u64, u64);

impl TupleHash {
    pub fn new() -> TupleHash {
        TupleHash(PRIME_5, 0)
    }

    pub fn add(&mut self, h: i64) {
        self.0 = self.0.wrapping_add((h as u64).wrapping_mul(PRIME_2)).rotate_left(31).wrapping_mul(PRIME_1);
        self.1 += 1;
    }

    pub fn end(&self) -> i64 {
        let h = self.0.wrapping_add(self.1 ^ (PRIME_5 ^ 3527539)) as i64;
        if h == -1 { 1546275796 } else { h }
    }
}

macro_rules! tuple {
    ($count:expr, $($name:ident $i:tt),*) => {
        impl<$($name: Value),*> Value for ($($name,)*) {
            fn to_v(&self) -> V {
                V::Tuple(Packed::from([$(self.$i.to_v()),*]))
            }
            #[inline]
            fn into_v(self) -> V {
                V::Tuple(Packed::from([$(self.$i.into_v()),*]))
            }
            fn from_v(v: &V) -> R<($($name,)*)> {
                match v {
                    V::Tuple(items) if items.len() == $count => Ok(($($name::from_v(&items[$i])?,)*)),
                    _ => Err(bad_type("a tuple", v)),
                }
            }
            fn repr(&self, out: &mut String) -> R<()> {
                out.push('(');
                $(
                    if $i > 0 {
                        out.push_str(", ");
                    }
                    self.$i.repr(out)?;
                )*
                out.push_str(if $count == 1 { ",)" } else { ")" });
                Ok(())
            }
            fn equal(&self, other: &Self) -> R<bool> {
                $(
                    if !self.$i.equal(&other.$i)? {
                        return Ok(false);
                    }
                )*
                Ok(true)
            }
            fn less(&self, other: &Self) -> R<bool> {
                $(
                    if !self.$i.equal(&other.$i)? {
                        return self.$i.less(&other.$i);
                    }
                )*
                Ok(false)
            }
            fn hash(&self) -> R<i64> {
                let mut h = TupleHash::new();
                $( h.add(self.$i.hash()?); )*
                Ok(h.end())
            }
            fn truth(&self) -> R<bool> {
                Ok(true)
            }
            fn is_plain() -> bool {
                true $(&& $name::is_plain())*
            }
            fn runs(&self) -> bool {
                false $(|| self.$i.runs())*
            }
            fn is(&self, other: &Self) -> bool {
                true $(&& self.$i.is(&other.$i))*
            }
            fn equal_at_once(&self, other: &Self) -> Option<bool> {
                $(
                    let found = self.$i.equal_at_once(&other.$i);
                    if found != Some(true) {
                        return found;
                    }
                )*
                Some(true)
            }
        }
    };
}

tuple!(1, A 0);
tuple!(2, A 0, B 1);
tuple!(3, A 0, B 1, C 2);
tuple!(4, A 0, B 1, C 2, D 3);
tuple!(5, A 0, B 1, C 2, D 3, E 4);
tuple!(6, A 0, B 1, C 2, D 3, E 4, F 5);
tuple!(7, A 0, B 1, C 2, D 3, E 4, F 5, G 6);
tuple!(8, A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);

macro_rules! packed {
    ($($count:expr),*) => {
        $(
            impl<T> From<[T; $count]> for Packed<T> {
                #[inline]
                fn from(items: [T; $count]) -> Packed<T> {
                    Packed::of(Vec::from(items))
                }
            }
        )*
    };
}

packed!(4, 5, 6, 7, 8);

impl<T> From<[T; 1]> for Packed<T> {
    #[inline]
    fn from(items: [T; 1]) -> Packed<T> {
        Packed::one(items)
    }
}

impl<T> From<[T; 2]> for Packed<T> {
    #[inline]
    fn from(items: [T; 2]) -> Packed<T> {
        Packed::two(items)
    }
}

impl<T> From<[T; 3]> for Packed<T> {
    #[inline]
    fn from(items: [T; 3]) -> Packed<T> {
        Packed::three(items)
    }
}

#[inline]
pub fn pair(a: V, b: V) -> V {
    V::Tuple(Packed::two([a, b]))
}

pub fn tuple(items: Vec<V>) -> V {
    if items.is_empty() { empty_tuple() } else { V::Tuple(Packed::of(items)) }
}

thread_local! {
    static EMPTY: std::cell::Cell<Option<&'static V>> = const { std::cell::Cell::new(None) };
}

// `()`, of which there is only one
pub fn empty_tuple() -> V {
    EMPTY.with(|e| match e.get() {
        Some(v) => v.clone(),
        None => {
            let v: &'static V = Box::leak(Box::new(V::Tuple(Packed::of(Vec::new()))));
            e.set(Some(v));
            v.clone()
        }
    })
}

pub fn text<T: Value>(v: &T) -> R<Str> {
    v.to_text()
}

pub fn repr<T: Value>(v: &T) -> R<Str> {
    let mut out = String::new();
    v.repr(&mut out)?;
    Ok(Str::from(out))
}

fn shown(v: &V) -> R<Str> {
    let mut out = String::new();
    show_v(v, &mut out)?;
    Ok(Str::from(out))
}

// str() of a value, which is the string itself for one
pub fn str_of(v: &V) -> R<Str> {
    match v {
        V::Str(s) => Ok(s.clone()),
        V::Obj(_) => match decimal_text(v) {
            Some(s) => Ok(s),
            None => shown(v),
        },
        _ => shown(v),
    }
}

// Hashes

const MODULUS: u64 = (1 << 61) - 1;

#[inline]
pub fn hash_int(v: i64) -> i64 {
    let size = v.unsigned_abs();
    let h = if size < MODULUS { size as i64 } else { (size % MODULUS) as i64 };
    if v >= 0 {
        h
    } else if h == 1 {
        -2
    } else {
        -h
    }
}

pub fn hash_big(v: &Big) -> i64 {
    let (_, rest) = v.divmod(&Big::from_u64(MODULUS, false));
    let rest = match rest.to_i64() {
        Some(r) => r,
        None => 0,
    };
    if !v.is_negative() || rest == 0 {
        return rest;
    }
    let h = rest - MODULUS as i64;
    if h == -1 { -2 } else { h }
}

pub fn hash_float(x: f64) -> i64 {
    if x - x != 0.0 {
        return if x != x { 0 } else if x > 0.0 { 314159 } else { -314159 };
    }
    let (mut m, mut e) = frexp(x.abs());
    let mut h = 0u64;
    while m != 0.0 {
        h = ((h << 28) & MODULUS) | h >> 33;
        m *= 268435456.0;
        e -= 28;
        let y = m as u64;
        m -= y as f64;
        h += y;
        if h >= MODULUS {
            h -= MODULUS;
        }
    }
    let e = if e >= 0 { e % 61 } else { 60 - (-1 - e) % 61 };
    h = ((h << e) & MODULUS) | h >> (61 - e);
    let h = if x < 0.0 { -(h as i64) } else { h as i64 };
    if h == -1 { -2 } else { h }
}

// The fraction from 0.5 to 1, and the power of two
pub fn frexp(x: f64) -> (f64, i64) {
    if x == 0.0 || x - x != 0.0 {
        return (x, 0);
    }
    let bits = x.to_bits();
    let e = ((bits >> 52) & 2047) as i64;
    if e == 0 {
        let (m, e) = frexp(x * 18014398509481984.0);
        return (m, e - 54);
    }
    (f64::from_bits((bits & !(2047 << 52)) | (1022 << 52)), e - 1022)
}

#[inline]
pub fn mix(h: u64) -> u64 {
    let h = (h ^ (h >> 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^ (h >> 29)
}

// A stable sort that may raise. It only asks whether one item is less than another, as CPython does.
pub fn merge_sort<T: Value>(items: Vec<T>, reverse: bool) -> R<Vec<T>> {
    let mut v = items;
    let len = v.len();
    // Runs of eight items are sorted by insertion first.
    let mut at = 0;
    while at < len {
        let end = if at + 8 < len { at + 8 } else { len };
        let mut i = at + 1;
        while i < end {
            let mut j = i;
            while j > at && (if reverse { v[j - 1].less(&v[j])? } else { v[j].less(&v[j - 1])? }) {
                v.swap(j - 1, j);
                j -= 1;
            }
            i += 1;
        }
        at = end;
    }
    let mut width = 8;
    while width < len {
        let mut out = Vec::with_capacity(len);
        let mut at = 0;
        while at < len {
            let mid = if at + width < len { at + width } else { len };
            let end = if mid + width < len { mid + width } else { len };
            let (mut i, mut j) = (at, mid);
            while i < mid && j < end {
                if if reverse { v[i].less(&v[j])? } else { v[j].less(&v[i])? } {
                    out.push(v[j].clone());
                    j += 1;
                } else {
                    out.push(v[i].clone());
                    i += 1;
                }
            }
            out.extend_from_slice(&v[i..mid]);
            out.extend_from_slice(&v[j..end]);
            at = end;
        }
        v = out;
        width *= 2;
    }
    Ok(v)
}
