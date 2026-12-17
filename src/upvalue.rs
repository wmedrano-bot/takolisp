use crate::{Handle, Slab, SlabOverflow, val::Val};

#[derive(Clone, Debug)]
pub(crate) enum Upvalue {
    /// A reference to a value on the stack.
    Open(usize),
    /// A captured reference.
    Closed(Val),
}

/// The open upvalues that reference values within the current stack frame. Sorted by index.
#[derive(Debug, Default)]
pub(crate) struct OpenUpvalues(Vec<OpenUpvalue>);

#[derive(Debug)]
struct OpenUpvalue {
    idx: usize,
    upvalue: Handle<Upvalue>,
}

impl OpenUpvalues {
    pub fn open(
        &mut self,
        idx: usize,
        slab: &mut Slab<Upvalue>,
    ) -> Result<Handle<Upvalue>, SlabOverflow> {
        let found_upvalue = self
            .0
            .binary_search_by_key(&idx, |open_upvalue| open_upvalue.idx);
        match found_upvalue {
            Ok(found_idx) => Ok(self.0[found_idx].upvalue),
            Err(insert_idx) => {
                let upvalue = slab.insert(Upvalue::Open(idx))?;
                self.0.insert(insert_idx, OpenUpvalue { idx, upvalue });
                Ok(upvalue)
            }
        }
    }

    pub fn close(self, stack: &[Val], slab: &mut Slab<Upvalue>) {
        for OpenUpvalue { idx, upvalue } in self.0 {
            let val = stack.get(idx).copied().unwrap_or(Val::Undefined);
            let Ok(upvalue) = slab.get_mut(upvalue) else {
                std::hint::cold_path();
                continue;
            };
            *upvalue = Upvalue::Closed(val);
        }
    }
}

/// Where a closure captures a value from in its immediately enclosing function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpvalueSource {
    /// A local slot (parameter or let binding) in the immediately enclosing function.
    Local(usize),
    /// A capture slot in the immediately enclosing closure.
    Capture(usize),
}
