use crate::{
    Handle, Vm,
    collections::IntSet,
    heap::Heap,
    upvalue::Upvalue,
    val::{
        Pair, Val,
        function::{BytecodeFunction, ClosureFunction, Instruction},
    },
};

pub struct GarbageCollector<'a> {
    heap: &'a mut Heap,
    strings: IntSet,
    pairs: IntSet,
    vecs: IntSet,
    bytecode_functions: IntSet,
    closure_functions: IntSet,
    upvalues: IntSet,
}

impl<'a> GarbageCollector<'a> {
    #[must_use]
    pub fn new(vm: &'a mut Vm) -> Self {
        let heap = &mut vm.heap;
        let strings = IntSet::with_capacity(heap.strings.slots_count());
        let pairs = IntSet::with_capacity(heap.pairs.slots_count());
        let vecs = IntSet::with_capacity(heap.vecs.slots_count());
        let bytecode_functions = IntSet::with_capacity(heap.bytecode_functions.slots_count());
        let closure_functions = IntSet::with_capacity(heap.closure_functions.slots_count());
        let upvalues = IntSet::with_capacity(heap.upvalues.slots_count());
        let mut gc = GarbageCollector {
            heap,
            strings,
            pairs,
            vecs,
            bytecode_functions,
            closure_functions,
            upvalues,
        };
        for module in vm.modules.values() {
            for val in module.values() {
                gc.mark(val);
            }
        }
        gc.mark_all(&vm.stack);
        gc
    }

    pub fn mark(&mut self, val: Val) {
        // TODO: Guard fn mark against deep recursion.
        match val {
            Val::String(handle) => {
                self.strings.insert(handle.index()).ok();
            }
            Val::Pair(handle) => self.mark_pair(handle),
            Val::Vec(handle) => self.mark_vec(handle),
            Val::BytecodeFunction(handle) => self.mark_bytecode(handle),
            Val::ClosureFunction(handle) => self.mark_closure(handle),
            // Non garbage collected values.
            Val::Nil
            | Val::Undefined
            | Val::Bool(_)
            | Val::Int(_)
            | Val::Float(_)
            | Val::Symbol(_)
            | Val::NativeFunction(_) => {}
        }
    }

    pub fn mark_all(&mut self, vals: &[Val]) {
        for val in vals {
            self.mark(*val);
        }
    }

    fn mark_pair(&mut self, handle: Handle<Pair>) {
        if self.pairs.insert(handle.index()) != Ok(true) {
            return;
        }
        let Ok(pair) = self.heap.pairs.get(handle).copied() else {
            std::hint::cold_path();
            self.pairs.remove(handle.index());
            return;
        };
        self.mark(pair.car);
        self.mark(pair.cdr);
    }

    fn mark_vec(&mut self, handle: Handle<Vec<Val>>) {
        if self.vecs.insert(handle.index()) != Ok(true) {
            return;
        }
        let count = {
            let Ok(vec) = self.heap.vecs.get(handle) else {
                std::hint::cold_path();
                self.vecs.remove(handle.index());
                return;
            };
            vec.len()
        };
        let mut idx = 0;
        while idx < count {
            let Ok(vec) = self.heap.vecs.get(handle) else {
                std::hint::cold_path();
                return;
            };
            const BATCH_SIZE: usize = 16;
            let mut batch = [Val::Undefined; BATCH_SIZE];
            let mut current_batch_len = 0;
            while idx < count && current_batch_len < batch.len() {
                let val = vec[idx];
                idx += 1;
                if has_gc(val) {
                    batch[current_batch_len] = val;
                    current_batch_len += 1;
                }
            }
            self.mark_all(&batch[..current_batch_len]);
        }
    }

    fn mark_bytecode(&mut self, handle: Handle<BytecodeFunction>) {
        if self.bytecode_functions.insert(handle.index()) != Ok(true) {
            return;
        }
        let Ok(bytecode_function) = self.heap.bytecode_functions.get(handle) else {
            std::hint::cold_path();
            self.bytecode_functions.remove(handle.index());
            return;
        };
        let instructions = bytecode_function.instructions().clone();
        for instruction in instructions.iter() {
            match instruction {
                Instruction::PushConst(val) => self.mark(*val),
                Instruction::MakeClosure(handle) => self.mark(Val::BytecodeFunction(*handle)),
                Instruction::Define(_)
                | Instruction::SetLocal(_)
                | Instruction::Lookup(_, _)
                | Instruction::LookupLocal(_)
                | Instruction::LookupUpvalue(_)
                | Instruction::Eval(_)
                | Instruction::Pop(_)
                | Instruction::Jump(_)
                | Instruction::JumpIfNot(_)
                | Instruction::JumpIfFalseOrPop(_)
                | Instruction::JumpIfTrueOrPop(_)
                | Instruction::MarkLoaded(_)
                | Instruction::EnsureLoaded(_)
                | Instruction::Return => {}
            }
        }
    }

    fn mark_closure(&mut self, handle: Handle<ClosureFunction>) {
        if self.closure_functions.insert(handle.index()) != Ok(true) {
            return;
        }
        let (function_handle, upvalue_count) = {
            let Ok(closure) = self.heap.closure_functions.get(handle) else {
                std::hint::cold_path();
                self.closure_functions.remove(handle.index());
                return;
            };
            (closure.bytecode, closure.upvalues.len())
        };
        let mut idx = 0;
        while idx < upvalue_count {
            let Ok(closure) = self.heap.closure_functions.get(handle) else {
                std::hint::cold_path();
                return;
            };
            const BATCH_SIZE: usize = 16;
            let mut batch = [Val::Undefined; BATCH_SIZE];
            let mut current_batch_len = 0;
            while idx < upvalue_count && current_batch_len < batch.len() {
                let upvalue_handle = closure.upvalues[idx];
                idx += 1;
                if self.upvalues.insert(upvalue_handle.index()) != Ok(true) {
                    continue;
                }
                let Ok(upvalue) = self.heap.upvalues.get(upvalue_handle) else {
                    std::hint::cold_path();
                    self.upvalues.remove(upvalue_handle.index());
                    continue;
                };
                if let Upvalue::Closed(val) = upvalue
                    && has_gc(*val)
                {
                    batch[current_batch_len] = *val;
                    current_batch_len += 1;
                }
            }
            self.mark_all(&batch[..current_batch_len]);
        }
        self.mark_bytecode(function_handle);
    }

    pub fn sweep(self) {
        let heap = self.heap;
        heap.strings
            .retain(|handle| self.strings.contains(handle.index()));
        heap.pairs
            .retain(|handle| self.pairs.contains(handle.index()));
        heap.vecs
            .retain(|handle| self.vecs.contains(handle.index()));
        heap.bytecode_functions
            .retain(|handle| self.bytecode_functions.contains(handle.index()));
        heap.closure_functions
            .retain(|handle| self.closure_functions.contains(handle.index()));
        heap.upvalues
            .retain(|handle| self.upvalues.contains(handle.index()));
    }
}

fn has_gc(val: Val) -> bool {
    match val {
        Val::Nil
        | Val::Undefined
        | Val::Bool(_)
        | Val::Int(_)
        | Val::Float(_)
        | Val::Symbol(_)
        | Val::NativeFunction(_) => false,
        Val::String(_)
        | Val::Pair(_)
        | Val::Vec(_)
        | Val::BytecodeFunction(_)
        | Val::ClosureFunction(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use smol_str::SmolStr;

    use super::*;
    use crate::{
        InvalidHandle, ModuleId, symbol,
        val::function::{BytecodeFunctionBuilder, Instruction},
    };

    fn alloc_str(vm: &mut Vm, s: &str) -> Handle<SmolStr> {
        vm.heap.strings.insert(SmolStr::new(s)).unwrap()
    }

    fn alloc_bytecode(vm: &mut Vm, instructions: Vec<Instruction>) -> Handle<BytecodeFunction> {
        let func = BytecodeFunctionBuilder {
            instructions,
            ..Default::default()
        }
        .build();
        vm.heap.bytecode_functions.insert(func).unwrap()
    }

    fn alloc_closure(
        vm: &mut Vm,
        bytecode: Handle<BytecodeFunction>,
        upvalues: Vec<Handle<Upvalue>>,
    ) -> Handle<ClosureFunction> {
        vm.heap
            .closure_functions
            .insert(ClosureFunction {
                bytecode,
                upvalues: upvalues.into_boxed_slice(),
            })
            .unwrap()
    }

    #[test]
    fn unreachable_objects_are_collected() {
        let mut vm = Vm::default();
        let str_h = alloc_str(&mut vm, "dead");
        let pair_h = vm
            .heap
            .pairs
            .insert(Pair::new(Val::Int(1), Val::Nil))
            .unwrap();
        let vec_h = vm.heap.vecs.insert(vec![Val::Int(2)]).unwrap();
        let bc_h = alloc_bytecode(&mut vm, vec![Instruction::Return]);
        let upval_h = vm
            .heap
            .upvalues
            .insert(Upvalue::Closed(Val::Int(3)))
            .unwrap();
        let closure_h = alloc_closure(&mut vm, bc_h, vec![upval_h]);

        GarbageCollector::new(&mut vm).sweep();

        assert_eq!(vm.heap.strings.get(str_h), Err(InvalidHandle));
        assert_eq!(vm.heap.pairs.get(pair_h), Err(InvalidHandle));
        assert_eq!(vm.heap.vecs.get(vec_h), Err(InvalidHandle));
        assert_eq!(vm.heap.bytecode_functions.get(bc_h), Err(InvalidHandle));
        assert_eq!(vm.heap.closure_functions.get(closure_h), Err(InvalidHandle));
        assert!(vm.heap.upvalues.get(upval_h).is_err());
    }

    #[test]
    fn module_globals_are_retained() {
        let mut vm = Vm::new();
        let user_str = alloc_str(&mut vm, "user");
        let extra_str = alloc_str(&mut vm, "extra");
        let dead_str = alloc_str(&mut vm, "dead");

        vm.module_or_init(&ModuleId::USER)
            .insert(symbol!("a"), Val::String(user_str));
        vm.module_or_init(&ModuleId::internal(symbol!("extra")))
            .insert(symbol!("b"), Val::String(extra_str));

        GarbageCollector::new(&mut vm).sweep();

        assert_eq!(
            vm.heap.strings.get(user_str).map(SmolStr::as_str),
            Ok("user")
        );
        assert_eq!(
            vm.heap.strings.get(extra_str).map(SmolStr::as_str),
            Ok("extra")
        );
        assert_eq!(vm.heap.strings.get(dead_str), Err(InvalidHandle));
    }

    #[test]
    fn stack_values_are_retained() {
        let mut vm = Vm::default();
        let live_str = alloc_str(&mut vm, "on-stack");
        let dead_str = alloc_str(&mut vm, "unreferenced");

        vm.stack.extend([
            Val::Nil,
            Val::Undefined,
            Val::Bool(true),
            Val::Int(42),
            Val::Float(3.5),
            Val::Symbol(symbol!("sym")),
            Val::String(live_str),
        ]);

        GarbageCollector::new(&mut vm).sweep();

        assert_eq!(
            vm.heap.strings.get(live_str).map(SmolStr::as_str),
            Ok("on-stack")
        );
        assert_eq!(vm.heap.strings.get(dead_str), Err(InvalidHandle));
    }

    #[test]
    fn explicitly_marked_values_are_retained() {
        let mut vm = Vm::default();
        let inner_str = alloc_str(&mut vm, "inner");
        let marked_pair = vm
            .heap
            .pairs
            .insert(Pair::new(Val::String(inner_str), Val::Nil))
            .unwrap();
        let bulk_a = alloc_str(&mut vm, "bulk-a");
        let bulk_b = alloc_str(&mut vm, "bulk-b");
        let unmarked = alloc_str(&mut vm, "unmarked");

        let mut gc = GarbageCollector::new(&mut vm);
        gc.mark(Val::Pair(marked_pair));
        gc.mark_all(&[Val::String(bulk_a), Val::Int(1), Val::String(bulk_b)]);
        gc.sweep();

        assert!(vm.heap.pairs.get(marked_pair).is_ok());
        assert_eq!(
            vm.heap.strings.get(inner_str).map(SmolStr::as_str),
            Ok("inner")
        );
        assert_eq!(
            vm.heap.strings.get(bulk_a).map(SmolStr::as_str),
            Ok("bulk-a")
        );
        assert_eq!(
            vm.heap.strings.get(bulk_b).map(SmolStr::as_str),
            Ok("bulk-b")
        );
        assert_eq!(vm.heap.strings.get(unmarked), Err(InvalidHandle));
    }

    #[test]
    fn rooted_pair_retains_car_and_cdr() {
        let mut vm = Vm::default();
        let car_str = alloc_str(&mut vm, "car");
        let nested_car = alloc_str(&mut vm, "nested-car");
        let nested_cdr = alloc_str(&mut vm, "nested-cdr");
        let inner_pair = vm
            .heap
            .pairs
            .insert(Pair::new(Val::String(nested_car), Val::String(nested_cdr)))
            .unwrap();
        let outer_pair = vm
            .heap
            .pairs
            .insert(Pair::new(Val::String(car_str), Val::Pair(inner_pair)))
            .unwrap();

        let dead_str = alloc_str(&mut vm, "dead");
        let dead_pair = vm
            .heap
            .pairs
            .insert(Pair::new(Val::String(dead_str), Val::Nil))
            .unwrap();

        vm.stack.push(Val::Pair(outer_pair));

        GarbageCollector::new(&mut vm).sweep();

        assert!(vm.heap.pairs.get(outer_pair).is_ok());
        assert!(vm.heap.pairs.get(inner_pair).is_ok());
        assert!(vm.heap.strings.get(car_str).is_ok());
        assert!(vm.heap.strings.get(nested_car).is_ok());
        assert!(vm.heap.strings.get(nested_cdr).is_ok());
        assert_eq!(vm.heap.pairs.get(dead_pair), Err(InvalidHandle));
        assert_eq!(vm.heap.strings.get(dead_str), Err(InvalidHandle));
    }

    #[test]
    fn large_vec_retains_all_elements() {
        let mut vm = Vm::default();
        let mut elements = Vec::new();
        let mut live_strings = Vec::new();

        for i in 0..25 {
            elements.push(Val::Int(i));
            let s = alloc_str(&mut vm, &format!("item-{i}"));
            live_strings.push(s);
            elements.push(Val::String(s));
        }
        let nested_str = alloc_str(&mut vm, "nested");
        let nested_pair = vm
            .heap
            .pairs
            .insert(Pair::new(Val::String(nested_str), Val::Nil))
            .unwrap();
        elements.push(Val::Pair(nested_pair));

        let live_vec = vm.heap.vecs.insert(elements).unwrap();

        let dead_elem = alloc_str(&mut vm, "dead-elem");
        let dead_vec = vm.heap.vecs.insert(vec![Val::String(dead_elem)]).unwrap();

        vm.stack.push(Val::Vec(live_vec));

        GarbageCollector::new(&mut vm).sweep();

        assert!(vm.heap.vecs.get(live_vec).is_ok());
        for s in live_strings {
            assert!(vm.heap.strings.get(s).is_ok());
        }
        assert!(vm.heap.pairs.get(nested_pair).is_ok());
        assert!(vm.heap.strings.get(nested_str).is_ok());
        assert_eq!(vm.heap.vecs.get(dead_vec), Err(InvalidHandle));
        assert_eq!(vm.heap.strings.get(dead_elem), Err(InvalidHandle));
    }

    #[test]
    fn bytecode_retains_constants_and_nested_functions() {
        let mut vm = Vm::default();
        let inner_const = alloc_str(&mut vm, "inner-const");
        let inner_bc = alloc_bytecode(
            &mut vm,
            vec![
                Instruction::PushConst(Val::String(inner_const)),
                Instruction::Return,
            ],
        );

        let outer_const = alloc_str(&mut vm, "outer-const");
        let outer_bc = alloc_bytecode(
            &mut vm,
            vec![
                Instruction::PushConst(Val::String(outer_const)),
                Instruction::Define(symbol!("x")),
                Instruction::MakeClosure(inner_bc),
                Instruction::Eval(0),
                Instruction::Return,
            ],
        );

        let dead_const = alloc_str(&mut vm, "dead-const");
        let dead_bc = alloc_bytecode(
            &mut vm,
            vec![
                Instruction::PushConst(Val::String(dead_const)),
                Instruction::Return,
            ],
        );

        vm.stack.push(Val::BytecodeFunction(outer_bc));

        GarbageCollector::new(&mut vm).sweep();

        assert!(vm.heap.bytecode_functions.get(outer_bc).is_ok());
        assert!(vm.heap.strings.get(outer_const).is_ok());
        assert!(vm.heap.bytecode_functions.get(inner_bc).is_ok());
        assert!(vm.heap.strings.get(inner_const).is_ok());
        assert_eq!(vm.heap.bytecode_functions.get(dead_bc), Err(InvalidHandle));
        assert_eq!(vm.heap.strings.get(dead_const), Err(InvalidHandle));
    }

    #[test]
    fn closure_retains_bytecode_and_upvalues() {
        let mut vm = Vm::default();
        let bc_const = alloc_str(&mut vm, "bc-const");
        let bc_h = alloc_bytecode(
            &mut vm,
            vec![
                Instruction::PushConst(Val::String(bc_const)),
                Instruction::Return,
            ],
        );

        let stack_str = alloc_str(&mut vm, "open-slot");
        vm.stack.push(Val::String(stack_str));
        let open_upval = vm.heap.upvalues.insert(Upvalue::Open(0)).unwrap();
        let primitive_upval = vm
            .heap
            .upvalues
            .insert(Upvalue::Closed(Val::Int(9)))
            .unwrap();

        let mut upvalues = vec![open_upval, primitive_upval];
        let mut closed_upvalues = Vec::new();
        let mut closed_strings = Vec::new();
        for i in 0..20 {
            let s = alloc_str(&mut vm, &format!("cap-{i}"));
            let u = vm
                .heap
                .upvalues
                .insert(Upvalue::Closed(Val::String(s)))
                .unwrap();
            closed_strings.push(s);
            closed_upvalues.push(u);
            upvalues.push(u);
        }

        let live_closure = alloc_closure(&mut vm, bc_h, upvalues);

        let dead_bc = alloc_bytecode(&mut vm, vec![Instruction::Return]);
        let dead_str = alloc_str(&mut vm, "dead-cap");
        let dead_upval = vm
            .heap
            .upvalues
            .insert(Upvalue::Closed(Val::String(dead_str)))
            .unwrap();
        let dead_closure = alloc_closure(&mut vm, dead_bc, vec![dead_upval]);

        vm.stack.push(Val::ClosureFunction(live_closure));

        GarbageCollector::new(&mut vm).sweep();

        assert!(vm.heap.closure_functions.get(live_closure).is_ok());
        assert!(vm.heap.bytecode_functions.get(bc_h).is_ok());
        assert!(vm.heap.strings.get(bc_const).is_ok());
        assert!(vm.heap.upvalues.get(open_upval).is_ok());
        assert!(vm.heap.strings.get(stack_str).is_ok());
        assert!(vm.heap.upvalues.get(primitive_upval).is_ok());
        for (u, s) in closed_upvalues.into_iter().zip(closed_strings) {
            assert!(vm.heap.upvalues.get(u).is_ok());
            assert!(vm.heap.strings.get(s).is_ok());
        }

        assert_eq!(
            vm.heap.closure_functions.get(dead_closure),
            Err(InvalidHandle)
        );
        assert_eq!(vm.heap.bytecode_functions.get(dead_bc), Err(InvalidHandle));
        assert!(vm.heap.upvalues.get(dead_upval).is_err());
        assert_eq!(vm.heap.strings.get(dead_str), Err(InvalidHandle));
    }

    #[test]
    fn reachable_cycles_are_retained() {
        let mut vm = Vm::default();

        // Cyclic pair
        let pair_str = alloc_str(&mut vm, "pair-cycle");
        let pair_h = vm
            .heap
            .pairs
            .insert(Pair::new(Val::String(pair_str), Val::Nil))
            .unwrap();
        vm.heap.pairs.get_mut(pair_h).unwrap().cdr = Val::Pair(pair_h);

        // Cyclic vec
        let vec_str = alloc_str(&mut vm, "vec-cycle");
        let vec_h = vm.heap.vecs.insert(vec![Val::String(vec_str)]).unwrap();
        vm.heap.vecs.get_mut(vec_h).unwrap().push(Val::Vec(vec_h));

        // Cyclic closure via closed upvalue
        let closure_bc = alloc_bytecode(&mut vm, vec![Instruction::Return]);
        let closure_upval = vm.heap.upvalues.insert(Upvalue::Closed(Val::Nil)).unwrap();
        let closure_h = alloc_closure(&mut vm, closure_bc, vec![closure_upval]);
        *vm.heap.upvalues.get_mut(closure_upval).unwrap() =
            Upvalue::Closed(Val::ClosureFunction(closure_h));

        // Self-referencing bytecode
        let bc_h = alloc_bytecode(&mut vm, vec![]);
        *vm.heap.bytecode_functions.get_mut(bc_h).unwrap() = BytecodeFunctionBuilder {
            instructions: vec![Instruction::MakeClosure(bc_h)],
            ..Default::default()
        }
        .build();

        vm.stack.extend([
            Val::Pair(pair_h),
            Val::Vec(vec_h),
            Val::ClosureFunction(closure_h),
            Val::BytecodeFunction(bc_h),
        ]);

        GarbageCollector::new(&mut vm).sweep();

        assert!(vm.heap.pairs.get(pair_h).is_ok());
        assert!(vm.heap.strings.get(pair_str).is_ok());
        assert!(vm.heap.vecs.get(vec_h).is_ok());
        assert!(vm.heap.strings.get(vec_str).is_ok());
        assert!(vm.heap.closure_functions.get(closure_h).is_ok());
        assert!(vm.heap.upvalues.get(closure_upval).is_ok());
        assert!(vm.heap.bytecode_functions.get(closure_bc).is_ok());
        assert!(vm.heap.bytecode_functions.get(bc_h).is_ok());
    }

    #[test]
    fn unreachable_cycles_are_collected() {
        let mut vm = Vm::default();

        // Cyclic pair
        let pair_h = vm.heap.pairs.insert(Pair::new(Val::Nil, Val::Nil)).unwrap();
        vm.heap.pairs.get_mut(pair_h).unwrap().cdr = Val::Pair(pair_h);

        // Cyclic vec
        let vec_h = vm.heap.vecs.insert(vec![]).unwrap();
        vm.heap.vecs.get_mut(vec_h).unwrap().push(Val::Vec(vec_h));

        // Cyclic closure via closed upvalue
        let closure_bc = alloc_bytecode(&mut vm, vec![Instruction::Return]);
        let closure_upval = vm.heap.upvalues.insert(Upvalue::Closed(Val::Nil)).unwrap();
        let closure_h = alloc_closure(&mut vm, closure_bc, vec![closure_upval]);
        *vm.heap.upvalues.get_mut(closure_upval).unwrap() =
            Upvalue::Closed(Val::ClosureFunction(closure_h));

        // Self-referencing bytecode
        let bc_h = alloc_bytecode(&mut vm, vec![]);
        *vm.heap.bytecode_functions.get_mut(bc_h).unwrap() = BytecodeFunctionBuilder {
            instructions: vec![Instruction::MakeClosure(bc_h)],
            ..Default::default()
        }
        .build();

        GarbageCollector::new(&mut vm).sweep();

        assert_eq!(vm.heap.pairs.get(pair_h), Err(InvalidHandle));
        assert_eq!(vm.heap.vecs.get(vec_h), Err(InvalidHandle));
        assert_eq!(vm.heap.closure_functions.get(closure_h), Err(InvalidHandle));
        assert!(vm.heap.upvalues.get(closure_upval).is_err());
        assert_eq!(
            vm.heap.bytecode_functions.get(closure_bc),
            Err(InvalidHandle)
        );
        assert_eq!(vm.heap.bytecode_functions.get(bc_h), Err(InvalidHandle));
    }

    #[test]
    fn shared_objects_survive_partial_collection() {
        let mut vm = Vm::default();

        let shared_str = alloc_str(&mut vm, "shared");
        let live_pair = vm
            .heap
            .pairs
            .insert(Pair::new(Val::String(shared_str), Val::Nil))
            .unwrap();
        let dead_pair = vm
            .heap
            .pairs
            .insert(Pair::new(Val::String(shared_str), Val::Nil))
            .unwrap();

        let shared_bc = alloc_bytecode(&mut vm, vec![Instruction::Return]);
        let captured_str = alloc_str(&mut vm, "captured");
        let shared_upval = vm
            .heap
            .upvalues
            .insert(Upvalue::Closed(Val::String(captured_str)))
            .unwrap();
        let live_closure = alloc_closure(&mut vm, shared_bc, vec![shared_upval]);
        let dead_closure = alloc_closure(&mut vm, shared_bc, vec![shared_upval]);

        vm.stack
            .extend([Val::Pair(live_pair), Val::ClosureFunction(live_closure)]);

        GarbageCollector::new(&mut vm).sweep();

        assert!(vm.heap.pairs.get(live_pair).is_ok());
        assert_eq!(vm.heap.pairs.get(dead_pair), Err(InvalidHandle));
        assert!(vm.heap.strings.get(shared_str).is_ok());

        assert!(vm.heap.closure_functions.get(live_closure).is_ok());
        assert_eq!(
            vm.heap.closure_functions.get(dead_closure),
            Err(InvalidHandle)
        );
        assert!(vm.heap.bytecode_functions.get(shared_bc).is_ok());
        assert!(vm.heap.upvalues.get(shared_upval).is_ok());
        assert!(vm.heap.strings.get(captured_str).is_ok());
    }

    #[test]
    fn stale_handles_preserve_valid_siblings() {
        let mut vm = Vm::default();

        // Allocate and sweep objects to produce stale handles.
        let stale_str = alloc_str(&mut vm, "stale");
        let stale_pair = vm.heap.pairs.insert(Pair::new(Val::Nil, Val::Nil)).unwrap();
        let stale_vec = vm.heap.vecs.insert(vec![]).unwrap();
        let stale_bc = alloc_bytecode(&mut vm, vec![]);
        let stale_upval = vm.heap.upvalues.insert(Upvalue::Closed(Val::Nil)).unwrap();
        let stale_closure = alloc_closure(&mut vm, stale_bc, vec![]);

        GarbageCollector::new(&mut vm).sweep();

        // Build live containers that mix stale handles with valid siblings.
        let pair_sibling = alloc_str(&mut vm, "pair-sibling");
        let live_pair = vm
            .heap
            .pairs
            .insert(Pair::new(Val::Pair(stale_pair), Val::String(pair_sibling)))
            .unwrap();

        let vec_sibling = alloc_str(&mut vm, "vec-sibling");
        let live_vec = vm
            .heap
            .vecs
            .insert(vec![Val::Vec(stale_vec), Val::String(vec_sibling)])
            .unwrap();

        let live_bc = alloc_bytecode(&mut vm, vec![Instruction::Return]);
        let closure_sibling = alloc_str(&mut vm, "closure-sibling");
        let live_upval = vm
            .heap
            .upvalues
            .insert(Upvalue::Closed(Val::String(closure_sibling)))
            .unwrap();
        let live_closure = alloc_closure(&mut vm, live_bc, vec![stale_upval, live_upval]);

        vm.stack.extend([
            Val::Pair(live_pair),
            Val::Vec(live_vec),
            Val::ClosureFunction(live_closure),
        ]);

        let mut gc = GarbageCollector::new(&mut vm);
        gc.mark_all(&[
            Val::String(stale_str),
            Val::Pair(stale_pair),
            Val::Vec(stale_vec),
            Val::BytecodeFunction(stale_bc),
            Val::ClosureFunction(stale_closure),
        ]);
        gc.sweep();

        assert!(vm.heap.strings.get(pair_sibling).is_ok());
        assert!(vm.heap.strings.get(vec_sibling).is_ok());
        assert!(vm.heap.bytecode_functions.get(live_bc).is_ok());
        assert!(vm.heap.upvalues.get(live_upval).is_ok());
        assert!(vm.heap.strings.get(closure_sibling).is_ok());
    }

    #[test]
    fn unrooted_objects_are_collected_on_next_cycle() {
        let mut vm = Vm::default();
        let kept = alloc_str(&mut vm, "kept");
        let dropped = alloc_str(&mut vm, "dropped");

        vm.stack.extend([Val::String(kept), Val::String(dropped)]);

        GarbageCollector::new(&mut vm).sweep();
        assert!(vm.heap.strings.get(kept).is_ok());
        assert!(vm.heap.strings.get(dropped).is_ok());

        vm.stack.pop();
        GarbageCollector::new(&mut vm).sweep();

        assert!(vm.heap.strings.get(kept).is_ok());
        assert_eq!(vm.heap.strings.get(dropped), Err(InvalidHandle));
    }
}
