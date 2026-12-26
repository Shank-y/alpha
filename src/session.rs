//! Isolated persistent embeddable Core state. No host capability is implicit.
use crate::{
    core::{
        self,
        ir::Program,
        value::{Type, Value},
        Limits,
    },
    Diagnostic,
};
pub struct Session {
    program: Program,
    initial: Value,
    state: Value,
    update: String,
    limits: Limits,
}
impl Session {
    pub fn new(
        program: Program,
        init: &str,
        update: &str,
        limits: Limits,
    ) -> Result<Self, Diagnostic> {
        let require = |name: &str, count: usize| {
            let f = program
                .functions()
                .iter()
                .find(|f| f.name().eq_ignore_ascii_case(name))
                .ok_or_else(|| Diagnostic::new(1, "session function missing"))?;
            if f.parameters() != count
                || f.returns() != Type::Map
                || f.slots()[..count].iter().any(|s| s.ty != Type::Map)
            {
                return Err(Diagnostic::new(
                    1,
                    "session requires MAP state/event and MAP return",
                ));
            }
            Ok(())
        };
        require(init, 0)?;
        require(update, 2)?;
        let state = core::execute_function(&program, init, vec![], limits)?.return_value;
        Ok(Self {
            program,
            initial: state.clone(),
            state,
            update: update.to_ascii_uppercase(),
            limits,
        })
    }
    pub fn state(&self) -> &Value {
        &self.state
    }
    pub fn reset(&mut self) {
        self.state = self.initial.clone();
    }
    pub fn dispatch(&mut self, event: Value) -> Result<&Value, Diagnostic> {
        if !matches!(event, Value::Map(_)) {
            return Err(Diagnostic::new(1, "session event must be MAP"));
        }
        let next = core::execute_function(
            &self.program,
            &self.update,
            vec![self.state.clone(), event],
            self.limits,
        )?
        .return_value;
        self.state = next;
        Ok(&self.state)
    }
}
