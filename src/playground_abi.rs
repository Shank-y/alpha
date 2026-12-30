//! Browser worker byte protocol. Workers are disposable when execution times
//! out or Wasm traps; no OS or provider imports are exposed.
use crate::playground::{Playground, RESPONSE_LIMIT, RUNTIME_LIMIT};
use std::cell::RefCell;
thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static STATE: RefCell<Playground> = RefCell::new(Playground::default());
}
#[no_mangle]
pub extern "C" fn alpha_playground_version() -> u32 {
    1
}
#[no_mangle]
pub extern "C" fn alpha_playground_reset() {
    INPUT.with(|v| v.borrow_mut().clear());
    OUTPUT.with(|v| v.borrow_mut().clear());
}
#[no_mangle]
pub extern "C" fn alpha_playground_push(byte: u32) -> u32 {
    INPUT.with(|v| {
        let mut v = v.borrow_mut();
        if byte > 255 || v.len() >= RUNTIME_LIMIT {
            0
        } else {
            v.push(byte as u8);
            1
        }
    })
}
#[no_mangle]
pub extern "C" fn alpha_playground_dispatch(op: u32) -> u32 {
    let bytes = INPUT.with(|v| std::mem::take(&mut *v.borrow_mut()));
    let response=STATE.with(|state|{
        let mut state=state.borrow_mut();
        match op {
            0=>state.reply(&bytes),
            1=>match state.set_runtime(bytes){
                Ok(())=>serde_json::json!({"ok":true,"result":{"ready":true}}),
                Err(d)=>serde_json::json!({"ok":false,"diagnostic":{"line":d.line,"message":d.message}}),
            },
            _=>serde_json::json!({"ok":false,"diagnostic":{"line":1,"message":"unknown playground operation"}}),
        }
    });
    let mut out = response.to_string().into_bytes();
    let mut ok = response["ok"] == true;
    if out.len() > RESPONSE_LIMIT {
        ok = false;
        out = br#"{"ok":false,"diagnostic":{"line":1,"message":"playground response limit"}}"#
            .to_vec();
    }
    OUTPUT.with(|v| *v.borrow_mut() = out);
    u32::from(ok)
}
#[no_mangle]
pub extern "C" fn alpha_playground_output_len() -> usize {
    OUTPUT.with(|v| v.borrow().len())
}
#[no_mangle]
pub extern "C" fn alpha_playground_output_byte(index: usize) -> u32 {
    OUTPUT.with(|v| v.borrow().get(index).copied().map_or(256, u32::from))
}
