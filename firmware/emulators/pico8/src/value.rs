/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Values, tables, and the garbage-collected heap that holds tables,
//! closures and captured-variable cells.

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::sync::atomic::{AtomicU32, Ordering};

use hashbrown::HashTable;

use crate::compile::Function;
use crate::fix::Fix;
use crate::vm::{Coroutine, NativeFn};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TableId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FuncId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ThreadId(u32);

impl StrId {
    /// For generated code.
    pub fn word(self) -> u32 {
        self.0
    }
}

#[cfg(feature = "jit")]
impl TableId {
    /// For generated code.
    pub fn word(self) -> u32 {
        self.0
    }
}

/// A string in the heap. Equal strings have the same id, so comparing and
/// hashing strings never reads their bytes ([`Heap::string`] does).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StrId(u32);

/// Names the interpreter looks up itself; every heap starts with them.
pub const INDEX: StrId = StrId(0);
pub const NEWINDEX: StrId = StrId(1);
pub const EQ: StrId = StrId(2);

/// A whole word for the tag leaves no padding after it, which the compiler
/// would copy byte by byte with every value.
#[derive(Clone, Copy, Debug, Default)]
#[repr(u32)]
pub enum Value {
    #[default]
    Nil,
    Bool(bool),
    Num(Fix),
    Str(StrId),
    Table(TableId),
    Function(FuncId),
    Native(NativeFn),
    Thread(ThreadId),
    /// A captured local's cell, stored in its frame slot. Programs never
    /// see this: reading the slot reads through the cell.
    Cell(CellId),
}

#[cfg(target_pointer_width = "32")]
const _: () = assert!(size_of::<Value>() == 8);

impl Value {
    /// A string's id, for generated code.
    #[cfg(feature = "jit")]
    pub fn string_word(&self) -> Option<u32> {
        match self {
            Value::Str(StrId(id)) => Some(*id),
            _ => None,
        }
    }

    /// Store a number, without dropping the old value when it is one.
    #[inline(always)]
    pub fn set_num(&mut self, n: Fix) {
        match self {
            Value::Num(slot) => *slot = n,
            other => *other = Value::Num(n),
        }
    }

    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }

    pub fn num(value: i32) -> Value {
        Value::Num(Fix::from_int(value))
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Num(_) => "number",
            Value::Str(_) => "string",
            Value::Table(_) => "table",
            Value::Function(_) | Value::Native(_) => "function",
            Value::Thread(_) => "thread",
            Value::Cell(_) => "cell",
        }
    }

    fn key_hash(&self) -> u64 {
        spread(match self {
            Value::Bool(b) => u32::from(*b),
            Value::Num(n) => n.0 as u32,
            Value::Str(StrId(id)) => id ^ 0x6996_0000,
            Value::Table(TableId(id)) => id ^ 0x5a5a_0000,
            Value::Function(FuncId(id)) => id ^ 0xa5a5_0000,
            Value::Native(f) => *f as usize as u32,
            Value::Thread(ThreadId(id)) => id ^ 0x3c3c_0000,
            Value::Nil | Value::Cell(_) => 0,
        })
    }

    /// Raw equality (no metamethods), also used for table keys.
    pub fn raw_eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Table(a), Value::Table(b)) => a == b,
            (Value::Function(a), Value::Function(b)) => a == b,
            (Value::Native(a), Value::Native(b)) => core::ptr::fn_addr_eq(*a, *b),
            (Value::Thread(a), Value::Thread(b)) => a == b,
            _ => false,
        }
    }
}

/// The factor of [`spread`].
pub const SPREAD: u32 = 0x9e37_79b1;

/// Mix a 32-bit key into both halves of a hash: the hash table takes its
/// position from the low bits and its tag from the high ones, of 32 bits on
/// the frame and of 64 elsewhere.
const fn spread(key: u32) -> u64 {
    let product = key as u64 * SPREAD as u64;
    let mixed = (product >> 32) as u32 ^ product as u32;
    (mixed as u64) << 32 | mixed as u64
}

/// The hash of a string's bytes (FNV-1a).
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    spread(bytes.iter().fold(0x811c_9dc5, |hash: u32, &byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    }))
}

/// Tables with at most this many hash keys find them by looking at each.
pub(crate) const FEW_KEYS: usize = 8;
/// Limits of shared key lists: keys in one, and lists in all.
const SHARED_KEYS_MAX: usize = 64;
const SHARED_LISTS_MAX: usize = 2048;
/// At most this many lists of tables that are gone are kept for others, none
/// with room for more keys than [`SHARED_KEYS_MAX`].
const SPARE_LISTS_MAX: usize = 64;
/// Room for values that a collected table keeps for the next one. With no
/// limit every slot grows to the largest table it ever had: 27 MB in Brutal
/// Pico Race, which ran the frame out of memory.
const SPARE_VALUES_MAX: usize = 16;
/// Where a [`Hint`] says that its list does not have the key.
pub(crate) const ABSENT: u32 = u32::MAX;
/// [`Keys::index_at`] before anyone asked.
const UNKNOWN: u32 = u32::MAX - 1;

/// The hash keys of a table, in the order they were added. Tables given
/// the same names in the same order share one list, which never changes:
/// a new name leads to the next list. Other tables have a list of their
/// own, which only grows.
struct Keys {
    /// Different for every list there ever was.
    id: u32,
    keys: Vec<Value>,
    /// Finds a key's position, for more than [`FEW_KEYS`]: positions plus 1,
    /// each at its key's hash or in the next free place after it, 0 where
    /// there is none. At most half full. Generated code reads it too.
    index: Vec<u32>,
    /// Where `__index` is.
    index_at: Cell<u32>,
    /// The same for `__eq`.
    eq_at: Cell<u32>,
    /// Whether a [`Hint`] says that a key is not here: with another one a
    /// list that is not shared must get a new id.
    missed: Cell<bool>,
    /// Not 0 if one of the keys could belong into the array part.
    numbered: u32,
    shared: Option<Shared>,
}

fn new_id() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

struct Shared {
    /// The lists with one more key.
    next: RefCell<Vec<Rc<Keys>>>,
    /// The last names of this heap's shared lists: one for each.
    names: Rc<RefCell<Vec<StrId>>>,
    /// Lists that a table had for its own, empty.
    spare: Rc<RefCell<Vec<Rc<Keys>>>>,
}

impl Keys {
    fn new(shared: Option<Shared>) -> Self {
        Keys {
            id: new_id(),
            keys: Vec::new(),
            index: Vec::new(),
            index_at: Cell::new(UNKNOWN),
            eq_at: Cell::new(UNKNOWN),
            missed: Cell::new(false),
            numbered: 0,
            shared,
        }
    }

    /// The empty list every table starts with.
    fn root() -> Rc<Self> {
        Rc::new(Keys::new(Some(Shared {
            next: RefCell::default(),
            names: Rc::default(),
            spare: Rc::default(),
        })))
    }

    /// Nothing more uses this list: keep it for its storage, if `root` has
    /// room for it and tables do not share it.
    fn retire(mut this: Rc<Self>, root: &Self) {
        if let Some(keys) = Rc::get_mut(&mut this)
            && keys.shared.is_none()
            && keys.keys.capacity() <= SHARED_KEYS_MAX
            && let Some(Shared { spare, .. }) = &root.shared
            && let mut spare = spare.borrow_mut()
            && spare.len() < SPARE_LISTS_MAX
        {
            let (mut list, mut index) = (core::mem::take(&mut keys.keys), core::mem::take(&mut keys.index));
            list.clear();
            index.clear();
            *keys = Keys { keys: list, index, ..Keys::new(None) };
            spare.push(this);
        }
    }

    /// A list for one table with the keys of `self` and `key`.
    fn own(&self, key: Value) -> Rc<Self> {
        let spare = self.shared.as_ref().and_then(|shared| shared.spare.borrow_mut().pop());
        if let Some(mut own) = spare
            && let Some(keys) = Rc::get_mut(&mut own)
        {
            for &key in self.keys.iter().chain(&Some(key)) {
                keys.push(key);
            }
            return own;
        }
        Rc::new(self.copy(Some(key), None))
    }

    /// A list with the keys of `self`, plus `key` if given.
    fn copy(&self, key: Option<Value>, shared: Option<Shared>) -> Self {
        // A list of a table's own gets more keys.
        let least = if shared.is_none() { FEW_KEYS } else { 0 };
        let mut copy = Keys::new(shared);
        copy.keys.reserve_exact((self.keys.len() + 1).max(least));
        for &key in self.keys.iter().chain(&key) {
            copy.push(key);
        }
        copy
    }

    fn find(&self, key: &Value) -> Option<usize> {
        if self.keys.len() <= FEW_KEYS {
            return self.keys.iter().position(|k| k.raw_eq(key));
        }
        let mut slot = key.key_hash() as usize;
        loop {
            let i = (self.index[slot & (self.index.len() - 1)] as usize).checked_sub(1)?;
            if self.keys[i].raw_eq(key) {
                return Some(i);
            }
            slot += 1;
        }
    }

    fn push(&mut self, key: Value) {
        self.numbered |= u32::from(array_index(&key).is_some());
        self.keys.push(key);
        let count = self.keys.len();
        if count <= FEW_KEYS {
            return;
        }
        let mut first = count - 1;
        if count * 2 > self.index.len() {
            self.index.clear();
            self.index.resize((count * 2).next_power_of_two(), 0);
            first = 0;
        }
        let mask = self.index.len() - 1;
        for i in first..count {
            let mut slot = self.keys[i].key_hash() as usize & mask;
            while self.index[slot] != 0 {
                slot = (slot + 1) & mask;
            }
            self.index[slot] = i as u32 + 1;
        }
    }

    /// The shared list with `key` after these, if `self` is shared and
    /// that one can be.
    fn next(&self, key: &Value) -> Option<Rc<Keys>> {
        let Shared { next, names, spare } = self.shared.as_ref()?;
        let mut next = next.borrow_mut();
        if let Some(keys) = next.iter().find(|k| k.keys.last().is_some_and(|k| k.raw_eq(key))) {
            return Some(keys.clone());
        }
        let Value::Str(name) = *key else { return None };
        if self.keys.len() >= SHARED_KEYS_MAX || names.borrow().len() >= SHARED_LISTS_MAX {
            return None;
        }
        names.borrow_mut().push(name);
        let shared = Shared { next: RefCell::default(), names: names.clone(), spare: spare.clone() };
        let keys = Rc::new(self.copy(Some(*key), Some(shared)));
        next.push(keys.clone());
        Some(keys)
    }
}

/// Where a name in code was last found (an inline cache): the key list and
/// the position in it, or [`ABSENT`].
#[derive(Debug, Default)]
pub struct Hint {
    keys: Cell<u32>,
    at: Cell<u32>,
}

/// `Value`'s tags in memory, for generated code.
#[cfg(feature = "jit")]
pub mod tag {
    pub const BOOL: u32 = 1;
    pub const NUM: u32 = 2;
    pub const STR: u32 = 3;
    pub const TABLE: u32 = 4;
    pub const FUNCTION: u32 = 5;
    pub const NATIVE: u32 = 6;
    pub const CELL: u32 = 8;
}

/// Offsets of what generated code reads in the heap's structures.
#[cfg(feature = "jit")]
pub struct Layout {
    pub vec_ptr: i32,
    pub vec_len: i32,
    pub vec_capacity: i32,
    pub table_size: usize,
    pub table_keys_id: i32,
    pub table_values: i32,
    pub table_array: i32,
    pub table_dead: i32,
    pub table_watched: i32,
    pub hint_keys: i32,
    pub hint_at: i32,
    /// The metatable's id, and the word before or after it that is 0 if
    /// there is none.
    pub table_meta: i32,
    pub table_has_meta: i32,
    /// From a table to its [`Keys`], and from there to `index_at`.
    pub table_keys: i32,
    pub keys_index_at: i32,
    pub keys_eq_at: i32,
    pub keys_id: i32,
    pub keys_numbered: i32,
    pub keys_missed: i32,
    /// The keys themselves.
    pub keys_list: i32,
    pub keys_index: i32,
    pub text_size: usize,
    /// Where a string's bytes are, and how many.
    pub text_ptr: i32,
    pub text_len: i32,
    /// In the heap: what [`Heap::table_with_capacity`] uses.
    pub heap_free: i32,
    pub heap_marks: i32,
    pub heap_root: i32,
    pub heap_allocated: i32,
    pub heap_made: i32,
    pub closure_size: usize,
    pub closure_function: i32,
    pub closure_upvalues: i32,
    /// From an `Rc`'s pointer to its value.
    pub rc_value: i32,
    /// Offset of the table of globals from the first table.
    pub globals: u32,
    /// Address of the machine's memory.
    pub memory: u32,
}

#[cfg(feature = "jit")]
impl Layout {
    /// `None` if something is not laid out as generated code expects: the
    /// language does not promise all of it.
    pub fn find() -> Option<Self> {
        use core::mem::offset_of;
        let probe = |value: Value| -> [u32; 2] {
            // SAFETY: callers pass variants with a whole word after the tag.
            unsafe { core::mem::transmute_copy(&value) }
        };
        let values = [
            (Value::Num(Fix(7)), tag::NUM),
            (Value::Str(StrId(7)), tag::STR),
            (Value::Table(TableId(7)), tag::TABLE),
            (Value::Function(FuncId(7)), tag::FUNCTION),
            (Value::Cell(CellId(7)), tag::CELL),
        ];
        if size_of::<Value>() != 8 || values.into_iter().any(|(value, tag)| probe(value) != [tag, 7]) {
            return None;
        }
        // Slots of an arena hold their item from the start.
        let slot = Some(Value::Num(Fix(7)));
        let tables: Vec<Option<Table>> = alloc::vec![Some(Table::new(Keys::root()))];
        let table = tables.first()?.as_ref()?;
        if size_of_val(&slot) != 8
            || !core::ptr::addr_eq(&slot, slot.as_ref()?)
            || size_of::<Option<Table>>() != size_of::<Table>()
            || !core::ptr::addr_eq(tables.as_ptr(), table)
        {
            return None;
        }
        let bytes: Box<[u8]> = Box::from(&b"abc"[..]);
        // SAFETY: a boxed slice is two words: pointer and length.
        let words: [usize; 2] = unsafe { core::mem::transmute_copy(&bytes) };
        let bytes_at = if words == [bytes.as_ptr() as usize, 3] { [0, 4] } else { [4, 0] };
        let native: NativeFn = |_, _| Ok(0);
        if words[bytes_at[0] as usize / 4] != bytes.as_ptr() as usize
            || size_of::<Option<Text>>() != size_of::<Text>()
            || probe(Value::Native(native)) != [tag::NATIVE, native as usize as u32]
        {
            return None;
        }
        if size_of::<Option<TableId>>() != 8 || size_of::<Option<Closure>>() != size_of::<Closure>() {
            return None;
        }
        // SAFETY: both words of `Some` are written.
        let meta: [u32; 2] = unsafe { core::mem::transmute_copy(&Some(TableId(7))) };
        let meta_at = match meta {
            [1, 7] => 1,
            [7, 1] => 0,
            _ => return None,
        };
        // SAFETY: an `Rc` is one pointer, to its counts before the value.
        let counts: usize = unsafe { core::mem::transmute_copy(&table.keys) };
        let keys_at = Rc::as_ptr(&table.keys) as usize - counts;
        // How many there are of it comes first.
        let other = table.keys.clone();
        // SAFETY: the counts are two words.
        if unsafe { core::ptr::read_volatile(counts as *const usize) } != Rc::strong_count(&other) {
            return None;
        }
        let mut list: Vec<Value> = Vec::with_capacity(5);
        list.extend([Value::Nil; 3]);
        let pointer = list.as_ptr() as usize;
        // SAFETY: a vector is three words: pointer, length and capacity.
        let words: [usize; 3] = unsafe { core::mem::transmute_copy(&list) };
        let find = |what: usize| Some(words.iter().position(|&word| word == what)? as i32 * 4);
        Some(Layout {
            vec_ptr: find(pointer)?,
            vec_len: find(list.len())?,
            vec_capacity: find(list.capacity())?,
            table_size: size_of::<Table>(),
            table_keys_id: offset_of!(Table, keys_id) as i32,
            table_values: offset_of!(Table, values) as i32,
            table_array: offset_of!(Table, array) as i32,
            table_dead: offset_of!(Table, dead) as i32,
            table_watched: offset_of!(Table, watched) as i32,
            hint_keys: offset_of!(Hint, keys) as i32,
            hint_at: offset_of!(Hint, at) as i32,
            table_meta: offset_of!(Table, meta) as i32 + 4 * meta_at as i32,
            table_has_meta: offset_of!(Table, meta) as i32 + 4 * (1 - meta_at as i32),
            table_keys: offset_of!(Table, keys) as i32,
            keys_index_at: keys_at as i32 + offset_of!(Keys, index_at) as i32,
            keys_eq_at: keys_at as i32 + offset_of!(Keys, eq_at) as i32,
            keys_id: keys_at as i32 + offset_of!(Keys, id) as i32,
            keys_numbered: keys_at as i32 + offset_of!(Keys, numbered) as i32,
            keys_missed: keys_at as i32 + offset_of!(Keys, missed) as i32,
            keys_list: keys_at as i32 + offset_of!(Keys, keys) as i32,
            keys_index: keys_at as i32 + offset_of!(Keys, index) as i32,
            text_size: size_of::<Text>(),
            text_ptr: offset_of!(Text, bytes) as i32 + bytes_at[0],
            text_len: offset_of!(Text, bytes) as i32 + bytes_at[1],
            heap_free: (offset_of!(Heap, tables) + offset_of!(Arena<Table>, free)) as i32,
            heap_marks: (offset_of!(Heap, tables) + offset_of!(Arena<Table>, marks)) as i32,
            heap_root: offset_of!(Heap, root) as i32,
            heap_allocated: offset_of!(Heap, allocated) as i32,
            heap_made: offset_of!(Heap, made) as i32,
            closure_size: size_of::<Closure>(),
            closure_function: offset_of!(Closure, function) as i32,
            closure_upvalues: offset_of!(Closure, upvalues) as i32,
            // The same for all that are aligned to at most the counts.
            rc_value: keys_at as i32,
            globals: 0,
            memory: 0,
        })
    }
}

/// A table: an array part for keys `1..=n` and an insertion-ordered hash
/// part. Removing a hash key leaves a nil value so traversal with `next`
/// keeps its place; inserts drop those when most are nil.
pub struct Table {
    /// `keys.id`: field accesses need not read `keys` itself.
    keys_id: u32,
    /// One for each of `keys`.
    values: Vec<Value>,
    pub array: Vec<Value>,
    pub meta: Option<TableId>,
    keys: Rc<Keys>,
    /// Nils in `values`.
    dead: usize,
    /// The first this many `keys` keep their places, with a value or not.
    kept: usize,
    /// Not 0 if the collector must know when something is stored here, as it
    /// has looked already.
    watched: u32,
}

/// The array index a number key maps to, if it is a positive integer.
fn array_index(key: &Value) -> Option<usize> {
    match key {
        Value::Num(n) if n.0 & 0xffff == 0 && n.0 > 0 => Some((n.0 >> 16) as usize - 1),
        _ => None,
    }
}

impl Table {
    fn new(keys: Rc<Keys>) -> Self {
        Table {
            keys_id: keys.id,
            values: Vec::new(),
            array: Vec::new(),
            meta: None,
            keys,
            dead: 0,
            kept: 0,
            watched: 0,
        }
    }

    fn set_keys(&mut self, keys: Rc<Keys>) {
        self.keys_id = keys.id;
        self.keys = keys;
    }

    /// The value of `__index`, for a metatable.
    pub fn index_handler(&self) -> Value {
        self.handler(&self.keys.index_at, INDEX)
    }

    /// The value of `__eq`, for a metatable.
    pub fn eq_handler(&self) -> Value {
        self.handler(&self.keys.eq_at, EQ)
    }

    fn handler(&self, known: &Cell<u32>, name: StrId) -> Value {
        let mut at = known.get();
        if at == UNKNOWN {
            at = match self.keys.find(&Value::Str(name)) {
                Some(at) => at as u32,
                None if self.keys.shared.is_some() => ABSENT,
                None => return Value::Nil,
            };
            known.set(at);
        }
        self.values.get(at as usize).copied().unwrap_or_default()
    }

    /// The value under a name in code, trying where `hint` says first and
    /// remembering where the name was found.
    #[inline(always)]
    pub fn get_hinted(&self, key: StrId, hint: &Hint) -> Value {
        if hint.keys.get() == self.keys_id {
            return self.values.get(hint.at.get() as usize).copied().unwrap_or_default();
        }
        self.get_unhinted(key, hint)
    }

    #[inline(never)]
    fn get_unhinted(&self, key: StrId, hint: &Hint) -> Value {
        match self.locate(key, hint) {
            Some(i) => self.values[i],
            None => Value::Nil,
        }
    }

    /// Find `key` and remember where, or that it is missing.
    fn locate(&self, key: StrId, hint: &Hint) -> Option<usize> {
        self.locate_key(Value::Str(key), hint)
    }

    fn locate_key(&self, key: Value, hint: &Hint) -> Option<usize> {
        let found = self.keys.find(&key);
        hint.keys.set(self.keys_id);
        hint.at.set(found.map_or(ABSENT, |i| i as u32));
        if found.is_none() {
            self.keys.missed.set(true);
        }
        found
    }

    /// What a [`Hint`] for `key` would say: the key list and the position.
    #[cfg(feature = "jit")]
    pub fn place(&self, key: Value) -> (u32, u32) {
        let hint = Hint::default();
        self.locate_key(key, &hint);
        (hint.keys.get(), hint.at.get())
    }

    /// Replace the value under `key` if it has one, trying where `hint`
    /// says first as [`Self::get_hinted`] does. False if there is none, or
    /// if `value` is nil.
    pub fn replace_hinted(&mut self, key: StrId, value: Value, hint: &Hint) -> bool {
        if matches!(value, Value::Nil) {
            return false;
        }
        let at = if hint.keys.get() == self.keys_id {
            hint.at.get() as usize
        } else {
            self.locate(key, hint).unwrap_or(usize::MAX)
        };
        match self.values.get_mut(at) {
            Some(slot) if !matches!(slot, Value::Nil) => {
                *slot = value;
                true
            }
            _ => false,
        }
    }

    /// Store `value` under `key`, as for [`Self::get_hinted`].
    pub fn set_hinted(&mut self, key: StrId, value: Value, hint: &Hint) {
        if !self.replace_hinted(key, value, hint) {
            self.set(Value::Str(key), value);
        }
    }

    /// As [`Self::set_hinted`]. For generated code `grown` gets the shared
    /// list that a new key led from, and the address of the one it led to:
    /// those stay as long as the heap.
    pub fn set_field(&mut self, site: &crate::compile::Site, value: Value) {
        let (before, plain) = (self.keys_id, self.dead == 0);
        self.set_hinted(site.key, value, &site.hint);
        if cfg!(feature = "jit") && plain && self.keys_id != before && self.keys.shared.is_some() {
            // SAFETY: an `Rc` is one pointer.
            let address: usize = unsafe { core::mem::transmute_copy(&self.keys) };
            site.inherited.keys.set(before);
            site.inherited.at.set(address as u32);
        }
    }

    /// Replace the array item at the whole number `index` if it has a value;
    /// false if not, or if `value` is nil.
    pub fn replace_item(&mut self, index: Fix, value: Value) -> bool {
        if index.0 & 0xffff == 0
            && !matches!(value, Value::Nil)
            && let Some(slot) = self.array.get_mut(((index.0 >> 16) as usize).wrapping_sub(1))
            && !matches!(slot, Value::Nil)
        {
            *slot = value;
            return true;
        }
        false
    }

    pub fn get(&self, key: &Value) -> Value {
        if let Some(i) = array_index(key)
            && let Some(value) = self.array.get(i) {
                return *value;
            }
        self.keys.find(key).map_or(Value::Nil, |i| self.values[i])
    }

    pub fn get_int(&self, index: i32) -> Value {
        match usize::try_from(index - 1)
            .ok()
            .and_then(|i| self.array.get(i))
        {
            Some(value) => *value,
            None => self.get(&Value::num(index)),
        }
    }

    /// Store `value` (nil removes); a nil or invalid key is the caller's
    /// error to report.
    pub fn set(&mut self, key: Value, value: Value) {
        if let Some(i) = array_index(&key) {
            let len = self.array.len();
            if i < len {
                self.array[i] = value;
                if i + 1 == len {
                    while matches!(self.array.last(), Some(Value::Nil)) {
                        self.array.pop();
                    }
                }
                return;
            }
            if i == len && value.truthy_or_false() {
                self.array.push(value);
                self.remove_hash(&key);
                self.migrate_from_hash();
                return;
            }
            if value.truthy_or_false() && self.fills_gap(i) {
                self.array.resize(i, Value::Nil);
                for at in len..i {
                    if let Some(found) = self.keys.find(&Value::num(at as i32 + 1))
                        && !matches!(self.values[found], Value::Nil)
                    {
                        self.array[at] = core::mem::take(&mut self.values[found]);
                        self.dead += 1;
                    }
                }
                self.array.push(value);
                self.remove_hash(&key);
                self.migrate_from_hash();
                return;
            }
        }
        match self.keys.find(&key) {
            Some(i) => {
                if matches!(value, Value::Nil) && !matches!(self.values[i], Value::Nil) {
                    self.dead += 1;
                } else if !matches!(value, Value::Nil) && matches!(self.values[i], Value::Nil) {
                    self.dead -= 1;
                }
                self.values[i] = value;
            }
            None if matches!(value, Value::Nil) => {}
            None => {
                if self.dead > self.kept + 8 && self.dead * 2 > self.values.len() {
                    self.compact();
                }
                if let Some(keys) = self.keys.next(&key) {
                    self.set_keys(keys);
                } else {
                    match Rc::get_mut(&mut self.keys).filter(|keys| keys.shared.is_none()) {
                        Some(keys) => {
                            keys.push(key);
                            if keys.missed.take() {
                                keys.id = new_id();
                                self.keys_id = keys.id;
                            }
                        }
                        None => self.set_keys(self.keys.own(key)),
                    }
                }
                self.values.push(value);
            }
        }
    }

    /// Whether to have a value beyond the end of the array part in it, with
    /// nils between. `#` depends on it, and programs on that: as Lua does,
    /// when its hash part (a power of two) is full and more than half of the
    /// array part (another one) is in use then.
    #[inline(never)]
    fn fills_gap(&self, i: usize) -> bool {
        let hashed = self.values.len();
        if hashed != 0 && !hashed.is_power_of_two() {
            return false;
        }
        let room = (i + 1).next_power_of_two();
        if (self.array.len() + hashed + 1) * 2 <= room {
            return false;
        }
        let listed = self.array.iter().filter(|value| !matches!(value, Value::Nil)).count();
        let numbered = |(key, value): &(&Value, &Value)| !matches!(value, Value::Nil) && array_index(key).is_some_and(|at| at < room && at != i);
        (listed + self.keys.keys.iter().zip(&self.values).filter(numbered).count() + 1) * 2 > room
    }

    fn remove_hash(&mut self, key: &Value) {
        if let Some(i) = self.keys.find(key)
            && !matches!(self.values[i], Value::Nil)
        {
            self.values[i] = Value::Nil;
            self.dead += 1;
        }
    }

    /// After the array part grew, move following integer keys into it.
    fn migrate_from_hash(&mut self) {
        if self.values.len() == self.dead {
            return;
        }
        loop {
            let key = Value::num(self.array.len() as i32 + 1);
            let Some(i) = self.keys.find(&key) else { return };
            if matches!(self.values[i], Value::Nil) {
                return;
            }
            let value = core::mem::take(&mut self.values[i]);
            self.dead += 1;
            self.array.push(value);
        }
    }

    /// Give `key` a place that it keeps, for generated code.
    #[cfg(feature = "jit")]
    pub fn keep(&mut self, key: Value) {
        if self.keys.find(&key).is_none() {
            self.set(key, Value::Bool(false));
            self.set(key, Value::Nil);
        }
        self.kept = self.values.len();
    }

    /// The values, in the places that [`Self::place`] tells; good until a
    /// key is added.
    #[cfg(feature = "jit")]
    pub fn places(&self) -> *const Value {
        self.values.as_ptr()
    }

    /// Drop the keys whose values are nil.
    fn compact(&mut self) {
        let mut keys = Keys::new(None);
        let mut values = Vec::with_capacity(self.values.len());
        self.dead = 0;
        for (at, (&key, &value)) in self.keys.keys.iter().zip(&self.values).enumerate() {
            let dead = matches!(value, Value::Nil);
            if !dead || at < self.kept {
                keys.push(key);
                values.push(value);
                self.dead += usize::from(dead);
            }
        }
        self.values = values;
        self.set_keys(Rc::new(keys));
    }

    /// The border `#t`.
    pub fn len(&self) -> usize {
        self.array.len()
    }

    pub fn is_empty(&self) -> bool {
        self.array.is_empty()
    }

    /// The entry after `key` in traversal order: the array part, then the
    /// hash part. `None` means the key is not in the table.
    pub fn next(&self, key: &Value) -> Option<(Value, Value)> {
        let start = match key {
            Value::Nil => 0,
            _ => match array_index(key) {
                Some(i) if i < self.array.len() => i + 1,
                at => match (self.keys.find(key), at) {
                    (Some(found), _) => self.array.len() + 1 + found,
                    // Removed while visited, and the array part ends before.
                    (None, Some(_)) => self.array.len(),
                    (None, None) => return None,
                },
            },
        };
        for (i, &value) in self.array.iter().enumerate().skip(start) {
            if !matches!(value, Value::Nil) {
                return Some((Value::num(i as i32 + 1), value));
            }
        }
        let hash_start = start.saturating_sub(self.array.len());
        let found = self
            .keys
            .keys
            .iter()
            .zip(&self.values)
            .skip(hash_start)
            .find(|(_, v)| !matches!(v, Value::Nil));
        Some(found.map_or((Value::Nil, Value::Nil), |(&k, &v)| (k, v)))
    }

    /// Insert at array position `index` (1-based), shifting later items.
    pub fn insert(&mut self, index: usize, value: Value) {
        let at = index.saturating_sub(1).min(self.array.len());
        self.array.insert(at, value);
        self.migrate_from_hash();
    }

    /// Remove array position `index` (1-based), shifting later items.
    pub fn remove(&mut self, index: usize) -> Value {
        match index.checked_sub(1).filter(|&i| i < self.array.len()) {
            Some(i) => self.array.remove(i),
            None => Value::Nil,
        }
    }

    /// Empty the table, keeping its storage for reuse if it is small.
    fn clear(&mut self, root: &Rc<Keys>) {
        for values in [&mut self.array, &mut self.values] {
            values.clear();
            if values.capacity() > SPARE_VALUES_MAX {
                values.shrink_to_fit();
            }
        }
        self.keys_id = root.id;
        Keys::retire(core::mem::replace(&mut self.keys, root.clone()), root);
        self.dead = 0;
        self.kept = 0;
        self.watched = 0;
        self.meta = None;
    }

    /// Add the objects this holds to `pending`.
    fn trace(&mut self, pending: &mut Vec<Value>) {
        self.watched = 1;
        pending.extend(self.values().chain(&self.meta.map(Value::Table)).filter(|value| is_object(value)));
    }

    fn values(&self) -> impl Iterator<Item = &Value> {
        // Shared lists hold only names, which `Heap::collect` marks.
        let own = self.keys.shared.is_none().then_some(&self.keys.keys);
        self.array.iter().chain(&self.values).chain(own.into_iter().flatten())
    }
}

impl Value {
    /// Whether a value can go into the array part (anything but nil).
    fn truthy_or_false(&self) -> bool {
        !matches!(self, Value::Nil)
    }
}

/// A Lua function value: its prototype and captured cells.
pub struct Closure {
    pub function: Rc<Function>,
    pub upvalues: Vec<CellId>,
}

/// Slots that are reused once collected.
struct Arena<T> {
    items: Vec<Option<T>>,
    free: Vec<u32>,
    marks: Vec<Mark>,
    /// Items marked in this collection.
    marked: usize,
    /// Items that [`Arena::sweep_some`] has still to look at.
    unswept: core::ops::Range<usize>,
}

/// The collector's note on a slot. Apart from the items, so that it only
/// touches those that live, and few of those it frees.
#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
enum Mark {
    /// 0 for generated code.
    Unseen,
    Seen,
    /// Never collected.
    Pinned,
    /// Collected. The item may still be there, for its storage.
    Free,
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Arena {
            items: Vec::new(),
            free: Vec::new(),
            marks: Vec::new(),
            marked: 0,
            unswept: 0..0,
        }
    }
}

impl<T> Arena<T> {
    fn alloc(&mut self, item: T) -> u32 {
        match self.free.pop() {
            Some(id) => {
                self.items[id as usize] = Some(item);
                self.marks[id as usize] = Mark::Unseen;
                id
            }
            None => {
                self.items.push(Some(item));
                self.marks.push(Mark::Unseen);
                (self.items.len() - 1) as u32
            }
        }
    }

    /// The collected item that the next `alloc` replaces.
    fn spare(&mut self) -> Option<&mut T> {
        self.items[*self.free.last()? as usize].as_mut()
    }

    /// Give the item that `spare` returned a new life instead.
    fn revive(&mut self) -> Option<u32> {
        let id = self.free.pop()?;
        self.marks[id as usize] = Mark::Unseen;
        Some(id)
    }

    fn get(&self, id: u32) -> &T {
        debug_assert!(self.marks[id as usize] != Mark::Free, "collected object {id} used");
        match &self.items[id as usize] {
            Some(item) => item,
            None => unreachable!("collected object {id} used"),
        }
    }

    fn get_mut(&mut self, id: u32) -> &mut T {
        debug_assert!(self.marks[id as usize] != Mark::Free, "collected object {id} used");
        match &mut self.items[id as usize] {
            Some(item) => item,
            None => unreachable!("collected object {id} used"),
        }
    }

    /// Mark `id`; true if it was not marked before.
    fn mark(&mut self, id: u32) -> bool {
        let mark = &mut self.marks[id as usize];
        let new = *mark == Mark::Unseen;
        if new {
            *mark = Mark::Seen;
            self.marked += 1;
        }
        new
    }

    /// Have `sweep_some` free the unmarked items, which stay in place.
    fn sweep_later(&mut self) {
        // It finds those again. All in the list are behind it then: what is
        // made of them does not look like garbage.
        self.free.clear();
        self.unswept = 0..self.items.len();
        self.marked = 0;
    }

    /// Look at `count` items; true if none are left.
    fn sweep_some(&mut self, count: usize) -> bool {
        for id in self.unswept.by_ref().take(count) {
            let mark = &mut self.marks[id];
            match mark {
                Mark::Seen => *mark = Mark::Unseen,
                Mark::Pinned => {}
                Mark::Unseen | Mark::Free => {
                    *mark = Mark::Free;
                    self.free.push(id as u32);
                }
            }
        }
        self.unswept.is_empty()
    }

    fn marked(&mut self) -> impl Iterator<Item = &mut T> {
        let items = self.items.iter_mut().zip(&self.marks);
        items.filter(|(_, mark)| **mark == Mark::Seen).filter_map(|(item, _)| item.as_mut())
    }

    /// Free the unmarked items (telling `dead` first) and clear the marks;
    /// returns the live count.
    fn sweep(&mut self, mut dead: impl FnMut(u32, &mut Option<T>)) -> usize {
        let mut live = 0;
        for (id, mark) in self.marks.iter_mut().enumerate() {
            match mark {
                Mark::Seen => {
                    *mark = Mark::Unseen;
                    live += 1;
                }
                Mark::Pinned => live += 1,
                Mark::Unseen => {
                    *mark = Mark::Free;
                    self.free.push(id as u32);
                    dead(id as u32, &mut self.items[id]);
                }
                Mark::Free => {}
            }
        }
        live
    }
}

/// At most this many objects more than twice those alive may be made before
/// the next collection.
const EXTRA_MAX: usize = 16384;
/// Room for tables from the start (1.5 MB); few carts need more.
const TABLES: usize = 1 << 15;
/// Tables to look at when none are free.
const SWEPT: usize = 256;
/// Collect after this many new objects at least.
const MIN_THRESHOLD: usize = 1024;
/// Deferred collection may go one minimum collection batch past its trigger.
const DEFERRED_GC_LIMIT: usize = MIN_THRESHOLD;

/// An interned string.
struct Text {
    bytes: Box<[u8]>,
    hash: u64,
}

/// Every collectable object.
pub struct Heap {
    strings: Arena<Text>,
    /// Finds a string's id by its bytes.
    names: HashTable<u32>,
    /// The empty list of shared keys.
    root: Rc<Keys>,
    tables: Arena<Table>,
    closures: Arena<Closure>,
    cells: Arena<Value>,
    coroutines: Arena<Coroutine>,
    /// The collector's work list, kept between collections.
    pending: Vec<Value>,
    /// Whether a collection has begun ([`Heap::mark_some`]).
    marking: bool,
    /// Tables that changed after they were marked.
    changed: Vec<TableId>,
    allocated: usize,
    threshold: usize,
    live: usize,
    /// Collections so far.
    pub collections: u32,
    /// Objects made so far: tables, closures, cells.
    pub made: [u32; 3],
}

impl Default for Heap {
    fn default() -> Self {
        let mut heap = Heap {
            strings: Arena::default(),
            names: HashTable::new(),
            root: Keys::root(),
            // To grow later takes 20 ms on the frame.
            tables: Arena { items: Vec::with_capacity(TABLES), ..Arena::default() },
            closures: Arena::default(),
            cells: Arena::default(),
            coroutines: Arena::default(),
            pending: Vec::new(),
            marking: false,
            changed: Vec::new(),
            allocated: 0,
            threshold: 0,
            live: 0,
            collections: 0,
            made: [0; 3],
        };
        let names = (heap.pin(b"__index"), heap.pin(b"__newindex"), heap.pin(b"__eq"));
        debug_assert_eq!(names, (INDEX, NEWINDEX, EQ));
        heap
    }
}

impl Heap {
    /// Take the strings of `old`, whose other objects are gone: compiled
    /// code has the ids of its own. The next collection frees the rest.
    pub(crate) fn take_strings(&mut self, old: &mut Heap) {
        self.strings = core::mem::take(&mut old.strings);
        self.names = core::mem::take(&mut old.names);
        self.strings.marked = 0;
        self.strings.unswept = 0..0;
        for mark in &mut self.strings.marks {
            if *mark == Mark::Seen {
                *mark = Mark::Unseen;
            }
        }
    }

    /// The string with these bytes, if there is one.
    pub fn find_string(&self, bytes: &[u8]) -> Option<StrId> {
        self.find_hashed(hash_bytes(bytes), bytes)
    }

    fn find_hashed(&self, hash: u64, bytes: &[u8]) -> Option<StrId> {
        self.names
            .find(hash, |&id| *self.strings.get(id).bytes == *bytes)
            .map(|&id| StrId(id))
    }

    pub fn intern(&mut self, bytes: &[u8]) -> StrId {
        let hash = hash_bytes(bytes);
        if let Some(id) = self.find_hashed(hash, bytes) {
            return id;
        }
        // Long strings count for more: a cart that builds one piece by piece
        // leaves every length of it behind.
        self.allocated += 1 + bytes.len() / 1024;
        let id = self.strings.alloc(Text { bytes: bytes.into(), hash });
        let strings = &self.strings;
        self.names.insert_unique(hash, id, |&id| strings.get(id).hash);
        StrId(id)
    }

    /// A string value with these bytes.
    pub fn text(&mut self, bytes: &[u8]) -> Value {
        Value::Str(self.intern(bytes))
    }

    /// A string that is never collected: a name or constant in code.
    pub fn pin(&mut self, bytes: &[u8]) -> StrId {
        let id = self.intern(bytes);
        self.strings.marks[id.0 as usize] = Mark::Pinned;
        id
    }

    pub fn string(&self, id: StrId) -> &[u8] {
        &self.strings.get(id.0).bytes
    }

    /// A new empty table, in a collected one's storage if there is one: on
    /// the frame every allocation takes a lock shared by both cores.
    pub fn table_with_capacity(&mut self, array: usize, hash: usize) -> TableId {
        self.allocated += 1;
        self.made[0] += 1;
        while self.tables.free.is_empty() && !self.tables.sweep_some(SWEPT) {}
        if let Some(table) = self.tables.spare() {
            table.clear(&self.root);
            table.array.reserve(array);
            table.values.reserve(hash);
            if let Some(id) = self.tables.revive() {
                return TableId(id);
            }
        }
        let mut table = Table::new(self.root.clone());
        table.array.reserve_exact(array);
        table.values.reserve_exact(hash);
        TableId(self.tables.alloc(table))
    }

    /// An empty upvalue list for the next new closure, reused when possible.
    pub fn upvalue_list(&mut self) -> Vec<CellId> {
        let mut list = self.closures.spare().map(|closure| core::mem::take(&mut closure.upvalues)).unwrap_or_default();
        list.clear();
        list
    }

    pub fn new_closure(&mut self, closure: Closure) -> FuncId {
        self.allocated += 1;
        self.made[1] += 1;
        FuncId(self.closures.alloc(closure))
    }

    pub fn new_cell(&mut self, value: Value) -> CellId {
        self.allocated += 1;
        self.made[2] += 1;
        CellId(self.cells.alloc(value))
    }

    pub fn new_coroutine(&mut self, coroutine: Coroutine) -> ThreadId {
        self.allocated += 1;
        ThreadId(self.coroutines.alloc(coroutine))
    }

    pub fn coroutine(&self, id: ThreadId) -> &Coroutine {
        self.coroutines.get(id.0)
    }

    pub fn coroutine_mut(&mut self, id: ThreadId) -> &mut Coroutine {
        self.coroutines.get_mut(id.0)
    }

    pub fn table(&self, id: TableId) -> &Table {
        self.tables.get(id.0)
    }

    pub fn table_mut(&mut self, id: TableId) -> &mut Table {
        // Those not marked this time are watched since the last.
        let marked = self.marking && self.tables.marks[id.0 as usize] == Mark::Seen;
        let table = self.tables.get_mut(id.0);
        if core::mem::take(&mut table.watched) != 0 && marked {
            self.changed.push(id);
        }
        table
    }

    pub fn closure(&self, id: FuncId) -> &Closure {
        self.closures.get(id.0)
    }

    pub fn cell(&self, id: CellId) -> &Value {
        self.cells.get(id.0)
    }

    pub fn cell_mut(&mut self, id: CellId) -> &mut Value {
        self.cells.get_mut(id.0)
    }

    /// For generated code; good until something is allocated.
    #[cfg(feature = "jit")]
    #[inline(always)]
    pub(crate) fn view(&mut self, defer_gc: bool) -> crate::jit::View {
        let spare = if defer_gc { DEFERRED_GC_LIMIT } else { 0 };
        crate::jit::View {
            heap: (&raw mut *self).cast(),
            allocated_max: self.threshold.max(MIN_THRESHOLD).saturating_add(spare),
            tables: self.tables.items.as_ptr().cast(),
            cells: self.cells.items.as_ptr().cast(),
            closures: self.closures.items.as_ptr().cast(),
            strings: self.strings.items.as_ptr().cast(),
            ..Default::default()
        }
    }

    /// Whether enough has been allocated since the last collection.
    pub fn wants_collection(&self) -> bool {
        self.allocated > self.threshold.max(MIN_THRESHOLD)
    }

    /// Keep a runaway allocation from growing without bound while collection
    /// is deferred to a frame boundary.
    pub(crate) fn must_collect_urgently(&self) -> bool {
        self.allocated
            > self
                .threshold
                .max(MIN_THRESHOLD)
                .saturating_add(DEFERRED_GC_LIMIT)
    }

    /// Slots in use or free: tables, closures, cells.
    pub fn slots(&self) -> [usize; 3] {
        [
            self.tables.items.len(),
            self.closures.items.len(),
            self.cells.items.len(),
        ]
    }

    /// Number of live objects after the last collection.
    pub fn live(&self) -> usize {
        self.live
    }

    /// Begin or go on with marking for the next collection, for up to `count`
    /// values from `root`; true if there is nothing left to do now.
    pub(crate) fn mark_some(&mut self, root: Value, count: usize) -> bool {
        if !self.marking {
            if self.allocated * 4 <= self.threshold.max(MIN_THRESHOLD) {
                return true;
            }
            if !self.tables.sweep_some(SWEPT) {
                return false;
            }
            self.marking = true;
            self.pending.push(root);
        }
        self.mark(count);
        self.pending.is_empty()
    }

    /// Mark up to `count` values of `pending`, and add what they hold to it.
    fn mark(&mut self, count: usize) {
        let mut pending = core::mem::take(&mut self.pending);
        for _ in 0..count {
            let Some(value) = pending.pop() else { break };
            match value {
                Value::Str(StrId(id)) => {
                    self.strings.mark(id);
                }
                Value::Table(TableId(id)) => {
                    if self.tables.mark(id) {
                        self.tables.get_mut(id).trace(&mut pending);
                    }
                }
                Value::Function(FuncId(id)) => {
                    if self.closures.mark(id) {
                        let upvalues = &self.closures.get(id).upvalues;
                        pending.extend(upvalues.iter().map(|&cell| Value::Cell(cell)));
                    }
                }
                Value::Thread(ThreadId(id)) => {
                    if self.coroutines.mark(id) {
                        pending.extend(self.coroutines.get(id).roots().filter(is_object));
                    }
                }
                Value::Cell(CellId(id)) => {
                    if self.cells.mark(id) {
                        pending.extend(Some(*self.cells.get(id)).filter(is_object));
                    }
                }
                _ => {}
            }
        }
        self.pending = pending;
    }

    /// Mark from `roots` and free everything unreachable.
    pub(crate) fn collect(&mut self, roots: impl IntoIterator<Item = Value>) {
        self.tables.sweep_some(usize::MAX);
        if core::mem::take(&mut self.marking) {
            // What was marked may hold something else by now.
            for id in self.changed.drain(..) {
                self.tables.get_mut(id.0).trace(&mut self.pending);
            }
            self.pending.extend(self.cells.marked().map(|value| *value).filter(is_object));
            for coroutine in self.coroutines.marked() {
                self.pending.extend(coroutine.roots().filter(is_object));
            }
        }
        self.pending.extend(roots);
        self.mark(usize::MAX);
        if let Some(shared) = &self.root.shared {
            for &StrId(id) in shared.names.borrow().iter() {
                self.strings.mark(id);
            }
        }
        // Tables and closures stay in place for their storage.
        // Most garbage is tables: that is for later.
        let tables = self.tables.marked;
        self.tables.sweep_later();
        let closures = self.closures.sweep(|_, _| ());
        let names = &mut self.names;
        let strings = self.strings.sweep(|id, text| {
            if let Some(text) = text.take()
                && let Ok(entry) = names.find_entry(text.hash, |&other| other == id) {
                entry.remove();
            }
        });
        let live = strings + tables + closures + self.cells.sweep(|_, _| ()) + self.coroutines.sweep(|_, coroutine| *coroutine = None);
        self.allocated = 0;
        // More when there is little to mark: each collection also empties
        // the caches.
        self.live = live;
        self.threshold = live * 2 + (live * 2).min(EXTRA_MAX);
        self.collections += 1;
    }
}

pub(crate) fn is_object(value: &Value) -> bool {
    matches!(
        value,
        Value::Str(_) | Value::Table(_) | Value::Function(_) | Value::Cell(_) | Value::Thread(_)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn array_and_hash_parts() {
        let mut heap = Heap::default();
        let x = heap.text(b"x");
        let id = heap.table_with_capacity(0, 0);
        let t = heap.table_mut(id);
        t.set(Value::num(2), Value::num(20));
        t.set(Value::num(1), Value::num(10));
        assert_eq!(t.len(), 2, "key 2 migrates into the array");
        t.set(x, Value::num(5));
        assert!(t.get(&x).raw_eq(&Value::num(5)));
        t.set(Value::num(2), Value::Nil);
        assert_eq!(t.len(), 1);
        let (k, _) = t.next(&Value::Nil).unwrap();
        assert!(k.raw_eq(&Value::num(1)));
        let (k, _) = t.next(&k).unwrap();
        assert!(k.raw_eq(&x));
        assert!(matches!(t.next(&k), Some((Value::Nil, _))));
    }

    #[test]
    fn collects_unreachable_cycles() {
        let mut heap = Heap::default();
        let (a, b) = (heap.table_with_capacity(0, 0), heap.table_with_capacity(0, 0));
        let (name_a, name_b) = (heap.text(b"a"), heap.text(b"b"));
        heap.table_mut(a).set(name_b, Value::Table(b));
        heap.table_mut(b).set(name_a, Value::Table(a));
        let keep = heap.table_with_capacity(0, 0);
        heap.collect([Value::Table(keep)]);
        heap.tables.sweep_some(SWEPT);
        assert_eq!(heap.tables.free.len(), 2);
    }

    /// Slots that are used in turn must not all grow to the largest table.
    #[test]
    fn collected_tables_give_back_large_storage() {
        let mut heap = Heap::default();
        let id = heap.table_with_capacity(0, 0);
        for i in 1..=200 {
            heap.table_mut(id).set(Value::num(i), Value::num(i));
            heap.table_mut(id).set(Value::num(-i), Value::num(i));
        }
        heap.collect([]);
        let again = heap.table_with_capacity(0, 0);
        assert!(again == id, "the slot is used again");
        let table = heap.table(again);
        assert!(table.array.capacity() <= SPARE_VALUES_MAX && table.values.capacity() <= SPARE_VALUES_MAX);
    }

    #[test]
    fn collects_strings_nothing_names() {
        let mut heap = Heap::default();
        let kept = heap.table_with_capacity(0, 0);
        let (key, value) = (heap.text(b"key"), heap.text(b"value"));
        heap.table_mut(kept).set(key, value);
        heap.pin(b"pinned");
        heap.text(b"gone");
        heap.collect([Value::Table(kept)]);
        let there = [&b"key"[..], b"value", b"pinned", b"gone"].map(|s| heap.find_string(s).is_some());
        assert_eq!(there, [true, true, true, false]);
        // The freed id is used again, for a string of its own.
        let new = heap.text(b"new");
        assert!(heap.text(b"new").raw_eq(&new) && !heap.text(b"gone").raw_eq(&new));
    }

    #[test]
    fn tables_built_alike_share_their_keys() {
        let mut heap = Heap::default();
        let names: Vec<StrId> = (0..12).map(|i| heap.pin(&[b'a' + i])).collect();
        let hint = Hint::default();
        let make = |heap: &mut Heap, order: &[usize]| {
            let id = heap.table_with_capacity(0, 0);
            for &i in order {
                heap.table_mut(id).set(Value::Str(names[i]), Value::num(i as i32));
            }
            id
        };
        let forward: Vec<usize> = (0..12).collect();
        let backward: Vec<usize> = (0..12).rev().collect();
        let (a, b, c) = (make(&mut heap, &forward), make(&mut heap, &forward), make(&mut heap, &backward));
        assert_eq!(heap.table(a).keys_id, heap.table(b).keys_id);
        for id in [a, b, c, a] {
            assert!(heap.table(id).get_hinted(names[3], &hint).raw_eq(&Value::num(3)));
        }
        // A name that was missing, then is not.
        let missing = heap.pin(b"missing");
        let hint = Hint::default();
        assert!(matches!(heap.table(a).get_hinted(missing, &hint), Value::Nil));
        heap.table_mut(a).set_hinted(missing, Value::num(1), &hint);
        assert!(heap.table(a).get_hinted(missing, &hint).raw_eq(&Value::num(1)));
        assert!(matches!(heap.table(b).get_hinted(missing, &hint), Value::Nil));
        // Removed keys, then so many new ones that they are dropped.
        for &name in &names {
            heap.table_mut(b).set(Value::Str(name), Value::Nil);
        }
        heap.table_mut(b).set(Value::Bool(true), Value::num(9));
        assert!(matches!(heap.table(b).get_hinted(names[3], &hint), Value::Nil));
        let (key, value) = heap.table(b).next(&Value::Nil).unwrap();
        assert!(key.raw_eq(&Value::Bool(true)) && value.raw_eq(&Value::num(9)));
    }
}
