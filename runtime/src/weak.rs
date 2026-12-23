// Weak references: objects go when nothing else refers to them, and tell the references then.

use crate::*;
use std::cell::RefCell;
use std::rc::Rc;

// Gives the object, unless it is gone
pub type Up = Rc<dyn Fn() -> Option<V>>;

// The weak references to an object, as a field of it
pub struct Watch(RefCell<Option<Box<Vec<Up>>>>);

impl Watch {
    pub fn new() -> Watch {
        Watch(RefCell::new(None))
    }

    fn add(&self, up: Up) {
        let mut all = self.0.borrow_mut();
        match &mut *all {
            Some(all) => {
                // Now and then without those that are gone themselves
                if all.len() >= 8 && all.len().is_power_of_two() {
                    let alive: Vec<Up> = all.iter().filter(|up| up().is_some()).cloned().collect();
                    **all = alive;
                }
                all.push(up);
            }
            None => *all = Some(Box::new(vec![up])),
        }
    }

    fn alive(&self) -> Vec<V> {
        match &*self.0.borrow() {
            Some(all) => all.iter().filter_map(|up| up()).collect(),
            None => Vec::new(),
        }
    }

    // Leaves the references to an object that takes the place of this one.
    pub fn moved(&self) -> Watch {
        Watch(RefCell::new(self.0.replace(None)))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let all = match self.0.replace(None) {
            Some(all) => all,
            None => return,
        };
        for up in all.iter().rev() {
            if let Some(r) = up() {
                match getattr(&r, n::__callback__) {
                    Ok(V::None) | Err(_) => {}
                    Ok(f) => {
                        if let Err(e) = call(&f, &[r], &[]) {
                            ignored(&e, "the callback of a weak reference");
                        }
                    }
                }
            }
        }
    }
}

fn strong(v: &V) -> Up {
    let v = v.clone();
    Rc::new(move || Some(v.clone()))
}

fn up_of(v: &V) -> R<Up> {
    Ok(match v {
        V::Inst(i) if i.class().is_held() => {
            return Err(type_error(&format!("cannot create weak reference to '{}' object", type_name(v))));
        }
        V::Inst(i) => {
            let weak = Rc::downgrade(i);
            Rc::new(move || match weak.upgrade() {
                Some(i) => Some(V::Inst(i)),
                None => None,
            })
        }
        V::Func(f) => {
            let weak = Rc::downgrade(f);
            Rc::new(move || match weak.upgrade() {
                Some(f) => Some(V::Func(f)),
                None => None,
            })
        }
        V::Obj(o) => match o.weak() {
            Some(up) => up,
            None => strong(v),
        },
        // Nothing keeps a method that was just made.
        V::Bound(_) => Rc::new(|| None),
        V::None | V::Int(_) | V::Big(_) | V::Bool(_) | V::Float(_) | V::Complex(_) | V::Str(_) | V::Bytes(_) | V::ByteArray(_) | V::Tuple(_)
        | V::List(_) | V::Dict(_) | V::Range(_) | V::Slice(_) | V::NotImplemented | V::Ellipsis => {
            return Err(type_error(&format!("cannot create weak reference to '{}' object", type_name(v))));
        }
        _ => strong(v),
    })
}

// A function that gives the object, or None once it is gone
pub fn weak_hold(v: &V) -> R<V> {
    let up = up_of(v)?;
    Ok(native("weak", Rc::new(move |_: &[V], _: &[Kw]| -> R<V> {
        Ok(match up() {
            Some(v) => v,
            None => V::None,
        })
    })))
}

// Has the callback of the reference called when the object goes.
pub fn weak_watch(v: &V, reference: &V) -> R<()> {
    let up = up_of(reference)?;
    match v {
        V::Inst(i) => i.watch().add(up),
        V::Obj(o) => {
            if let Some(watch) = o.watch() {
                watch.add(up);
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn weak_all(v: &V) -> V {
    V::List(List::of(match v {
        V::Inst(i) => i.watch().alive(),
        V::Obj(o) => match o.watch() {
            Some(watch) => watch.alive(),
            None => Vec::new(),
        },
        _ => Vec::new(),
    }))
}
