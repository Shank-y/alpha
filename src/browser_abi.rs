//! Stable byte-oriented browser bridge, no foreign pointers or unsafe reads.
use crate::{app::App, core::bytecode};
use std::cell::RefCell;
const MAX_INPUT: usize = 4_194_304;
thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static SESSION: RefCell<Option<App>> = const { RefCell::new(None) };
}
#[no_mangle]
pub extern "C" fn alpha_reset_input() {
    INPUT.with(|b| b.borrow_mut().clear());
}
#[no_mangle]
pub extern "C" fn alpha_push_byte(byte: u32) -> u32 {
    INPUT.with(|b| {
        let mut b = b.borrow_mut();
        if byte > 255 || b.len() >= MAX_INPUT {
            0
        } else {
            b.push(byte as u8);
            1
        }
    })
}
#[no_mangle]
pub extern "C" fn alpha_output_len() -> usize {
    OUTPUT.with(|b| b.borrow().len())
}
#[no_mangle]
pub extern "C" fn alpha_output_byte(i: usize) -> u32 {
    OUTPUT.with(|b| b.borrow().get(i).copied().map_or(256, u32::from))
}
#[no_mangle]
pub extern "C" fn alpha_browser_version() -> u32 {
    1
}
#[no_mangle]
pub extern "C" fn alpha_dispatch(op: u32) -> u32 {
    let bytes = INPUT.with(|b| std::mem::take(&mut *b.borrow_mut()));
    if op == 4 {
        let (ok, response) = crate::core_abi::execute_packet(&bytes);
        OUTPUT.with(|out| *out.borrow_mut() = response.to_string().into_bytes());
        return ok;
    }
    let result: Result<serde_json::Value, String> = SESSION.with(|session| {
        let mut s = session.borrow_mut();
        if op == 0 {
            // A failed replacement must never leave a previous app callable.
            *s = None;
            let p = bytecode::decode(&bytes).map_err(|e| e.to_string())?;
            *s = Some(App::new(p).map_err(|e| e.to_string())?);
        } else {
            let app = s.as_mut().ok_or("application not initialized")?;
            match op {
                1 => {
                    let command: serde_json::Value =
                        serde_json::from_slice(&bytes).map_err(|_| "invalid browser command")?;
                    let m = command.as_object().ok_or("invalid browser command")?;
                    if m.len() != 2 {
                        return Err("unexpected browser command fields".into());
                    }
                    let key = m
                        .get("key")
                        .and_then(|v| v.as_str())
                        .ok_or("control key required")?;
                    let value = m.get("value").ok_or("control value required")?.clone();
                    app.dispatch(key, value).map_err(|e| e.to_string())?;
                }
                2 => app
                    .restore(std::str::from_utf8(&bytes).map_err(|_| "invalid storage text")?)
                    .map_err(|e| e.to_string())?,
                3 => {
                    let request: serde_json::Value =
                        serde_json::from_slice(&bytes).map_err(|_| "invalid route request")?;
                    let map = request.as_object().ok_or("invalid route request")?;
                    if map.len() != 2 {
                        return Err("unexpected route request fields".into());
                    }
                    let route = map
                        .get("route")
                        .and_then(|v| v.as_str())
                        .ok_or("route required")?;
                    let params = map
                        .get("params")
                        .ok_or("route parameters required")?
                        .clone();
                    app.route_with_params(route, params)
                        .map_err(|e| e.to_string())?;
                }
                _ => return Err("unknown browser command".into()),
            }
        }
        Ok(s.as_ref().unwrap().response())
    });
    let (ok, response) = match result {
        Ok(r) => (1, serde_json::json!({"ok":true,"app":r})),
        Err(e) => (0, serde_json::json!({"ok":false,"error":e})),
    };
    OUTPUT.with(|out| *out.borrow_mut() = response.to_string().into_bytes());
    ok
}
