//! Stable native/Wasm Core byte protocol. No pointers, allocation ownership
//! transfer, host capabilities or platform-dependent numeric representation.
use crate::core;
use std::cell::RefCell;
const MAX_PACKET: usize = 4_194_304;
thread_local! {
    static INPUT:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
    static OUTPUT:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
}
pub(crate) fn execute_packet(bytes: &[u8]) -> (u32, serde_json::Value) {
    let result = (|| -> Result<serde_json::Value, String> {
        let size = bytes.get(..4).ok_or("missing Core program length")?;
        let len = u32::from_le_bytes(size.try_into().unwrap()) as usize;
        let end = 4usize
            .checked_add(len)
            .ok_or("Core program length overflow")?;
        let program =
            core::bytecode::decode(bytes.get(4..end).ok_or("invalid Core program length")?)
                .map_err(|e| e.to_string())?;
        let inputs: Vec<String> = serde_json::from_slice(bytes.get(end..).ok_or("missing inputs")?)
            .map_err(|_| "invalid Core inputs")?;
        if inputs.len() > 64 || inputs.iter().any(|s| s.len() > 65536) {
            return Err("Core input limits".into());
        }
        let run =
            core::execute(&program, &inputs, core::Limits::default()).map_err(|e| e.to_string())?;
        Ok(
            serde_json::json!({"ok":true,"output":run.output,"return":run.return_value.to_string(),"steps":run.steps}),
        )
    })();
    match result {
        Ok(r) => (1, r),
        Err(e) => (0, serde_json::json!({"ok":false,"error":e})),
    }
}
#[no_mangle]
pub extern "C" fn alpha_core_abi_version() -> u32 {
    1
}
#[no_mangle]
pub extern "C" fn alpha_core_reset() {
    INPUT.with(|b| b.borrow_mut().clear());
    OUTPUT.with(|b| b.borrow_mut().clear());
}
#[no_mangle]
pub extern "C" fn alpha_core_push(byte: u32) -> u32 {
    INPUT.with(|b| {
        let mut b = b.borrow_mut();
        if byte > 255 || b.len() >= MAX_PACKET {
            0
        } else {
            b.push(byte as u8);
            1
        }
    })
}
#[no_mangle]
pub extern "C" fn alpha_core_execute() -> u32 {
    let bytes = INPUT.with(|b| std::mem::take(&mut *b.borrow_mut()));
    let (ok, result) = execute_packet(&bytes);
    OUTPUT.with(|o| *o.borrow_mut() = result.to_string().into_bytes());
    ok
}
#[no_mangle]
pub extern "C" fn alpha_core_output_len() -> usize {
    OUTPUT.with(|b| b.borrow().len())
}
#[no_mangle]
pub extern "C" fn alpha_core_output_byte(i: usize) -> u32 {
    OUTPUT.with(|b| b.borrow().get(i).copied().map_or(256, u32::from))
}
