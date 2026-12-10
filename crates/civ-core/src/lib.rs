//! The Civilization Box - zero-dependency Rust emergence engine.
//!
//! Five-layer civilization neural network with real reinforcement learning
//! (hand-written backpropagation + Adam, no ML framework):
//!
//!   L1 individual brains      - actor-critic + world-model regression
//!   L2 tribes                 - Hebbian collective reward shaping
//!   L3 settlements            - Hebbian co-presence links between tribes
//!   L4 civilizations           - memetic culture net, 24 techs, 20 eras
//!   L5 superorganism           - 24->16->24 integrator, phi index, coupling
//!
//! Everything is emergent: the engine only supplies physics, needs and
//! rewards; all behaviour, language, society and history arise from learning.

pub mod agent;
pub mod chronicle;
pub mod engine;
pub mod frame;
pub mod language;
pub mod layers;
pub mod nn;
pub mod noise;
pub mod rng;
pub mod world;

pub use engine::{Engine, POP_CAP};

// ---------------------------------------------------------------------------
// WASM ABI (bare wasm32-unknown-unknown, no wasm-bindgen)
//
// Pointer/length marshalling: outputs are written into growable static
// buffers whose linear-memory address is returned; lengths are returned by
// separate `_len` calls. Single-threaded by contract.
// ---------------------------------------------------------------------------

#[allow(static_mut_refs)]
static mut BUF0: Vec<u8> = Vec::new();
#[allow(static_mut_refs)]
static mut BUF1: Vec<u8> = Vec::new();
#[allow(static_mut_refs)]
static mut BUF2: Vec<u8> = Vec::new();

const BUF_A: usize = 0;
const BUF_B: usize = 1;
const BUF_C: usize = 2;

#[allow(static_mut_refs)]
fn with_buf(idx: usize, data: Vec<u8>) -> *const u8 {
    unsafe {
        let slot = match idx {
            BUF_A => &mut BUF0,
            BUF_B => &mut BUF1,
            _ => &mut BUF2,
        };
        slot.clear();
        slot.extend_from_slice(&data);
        slot.as_ptr()
    }
}

#[allow(static_mut_refs)]
fn buf_ptr(idx: usize) -> *const u8 {
    unsafe {
        match idx {
            BUF_A => BUF0.as_ptr(),
            BUF_B => BUF1.as_ptr(),
            _ => BUF2.as_ptr(),
        }
    }
}

#[allow(static_mut_refs)]
fn buf_len(idx: usize) -> u32 {
    let n = unsafe {
        match idx {
            BUF_A => BUF0.len(),
            BUF_B => BUF1.len(),
            _ => BUF2.len(),
        }
    };
    n as u32
}

fn engine_mut<'a>(ptr: *mut Engine) -> &'a mut Engine {
    unsafe { &mut *ptr }
}

/// Create a fresh world. Returns an opaque engine pointer.
#[no_mangle]
pub extern "C" fn engine_new(seed: u64) -> *mut Engine {
    Box::into_raw(Box::new(Engine::new(seed)))
}

/// Free an engine created by `engine_new` / `engine_load`.
#[no_mangle]
pub extern "C" fn engine_free(ptr: *mut Engine) {
    if !ptr.is_null() {
        unsafe { drop(Box::from_raw(ptr)) };
    }
}

/// Advance `n` ticks. Returns the new tick counter.
#[no_mangle]
pub extern "C" fn engine_tick(ptr: *mut Engine, n: u32) -> u32 {
    let e = engine_mut(ptr);
    e.tick_n(n);
    e.tick
}

/// God tool invocation. `tool` indexes GOD_NAMES.
#[no_mangle]
pub extern "C" fn engine_god(ptr: *mut Engine, tool: u8, x: u32, y: u32, r: u32, arg: f32) {
    let e = engine_mut(ptr);
    e.god(tool, x, y, r, arg);
}

/// Compact per-tick render frame (CBF1 binary). Call `_len` first, then `_ptr`.
#[no_mangle]
pub extern "C" fn engine_frame_len(ptr: *mut Engine) -> u32 {
    let e = engine_mut(ptr);
    with_buf(BUF_A, frame::view_frame(e));
    buf_len(BUF_A)
}

#[no_mangle]
pub extern "C" fn engine_frame_ptr(_ptr: *mut Engine) -> *const u8 {
    buf_ptr(BUF_A)
}

/// Terrain bytes: width u32 | height u32 | per-tile (biome | river<<4 | water<<5).
#[no_mangle]
pub extern "C" fn engine_terrain_len(ptr: *mut Engine) -> u32 {
    let e = engine_mut(ptr);
    with_buf(BUF_B, frame::terrain_bytes(e));
    buf_len(BUF_B)
}

#[no_mangle]
pub extern "C" fn engine_terrain_ptr(_ptr: *mut Engine) -> *const u8 {
    buf_ptr(BUF_B)
}

/// Full JSON statistics snapshot (stats modal / copilot feed).
#[no_mangle]
pub extern "C" fn engine_stats_len(ptr: *mut Engine) -> u32 {
    let e = engine_mut(ptr);
    with_buf(BUF_C, frame::stats_json(e).into_bytes());
    buf_len(BUF_C)
}

#[no_mangle]
pub extern "C" fn engine_stats_ptr(_ptr: *mut Engine) -> *const u8 {
    buf_ptr(BUF_C)
}

/// Deep JSON readout of one agent (brain inspector). Uses buffer A.
#[no_mangle]
pub extern "C" fn engine_detail_len(ptr: *mut Engine, agent_id: u32) -> u32 {
    let e = engine_mut(ptr);
    with_buf(BUF_A, frame::detail_json(e, agent_id).into_bytes());
    buf_len(BUF_A)
}

#[no_mangle]
pub extern "C" fn engine_detail_ptr(_ptr: *mut Engine) -> *const u8 {
    buf_ptr(BUF_A)
}

/// Bit-exact save file. Uses buffer B.
#[no_mangle]
pub extern "C" fn engine_save_len(ptr: *mut Engine) -> u32 {
    let e = engine_mut(ptr);
    with_buf(BUF_B, frame::save(e));
    buf_len(BUF_B)
}

#[no_mangle]
pub extern "C" fn engine_save_ptr(_ptr: *mut Engine) -> *const u8 {
    buf_ptr(BUF_B)
}

/// Restore an engine from a save file. Returns null on failure.
#[no_mangle]
pub extern "C" fn engine_load(data: *const u8, len: u32) -> *mut Engine {
    if data.is_null() {
        return std::ptr::null_mut();
    }
    let slice = unsafe { std::slice::from_raw_parts(data, len as usize) };
    match frame::load(slice) {
        Some(e) => Box::into_raw(Box::new(e)),
        None => std::ptr::null_mut(),
    }
}

/// 64-bit fingerprint of the complete state (debug / verification).
#[no_mangle]
pub extern "C" fn engine_fingerprint(ptr: *mut Engine) -> u64 {
    engine_mut(ptr).fingerprint()
}

#[no_mangle]
pub extern "C" fn engine_seed(ptr: *mut Engine) -> u64 {
    engine_mut(ptr).seed
}

#[no_mangle]
pub extern "C" fn engine_pop(ptr: *mut Engine) -> u32 {
    engine_mut(ptr).agents.len() as u32
}

#[cfg(test)]
mod abi_tests {
    use super::*;

    #[test]
    fn abi_roundtrip_new_tick_frame() {
        let e = engine_new(5);
        assert!(engine_pop(e) > 0);
        engine_tick(e, 100);
        let len = engine_frame_len(e);
        assert!(len > 32);
        let ptr = engine_frame_ptr(e);
        let bytes = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
        assert_eq!(&bytes[0..4], b"CBF1");
        let tlen = engine_terrain_len(e);
        assert_eq!(tlen as usize, 8 + crate::world::N);
        // save -> load through the ABI
        let slen = engine_save_len(e);
        let sptr = engine_save_ptr(e);
        let sbytes = unsafe { std::slice::from_raw_parts(sptr, slen as usize) }.to_vec();
        let e2 = engine_load(sbytes.as_ptr(), slen);
        assert!(!e2.is_null());
        assert_eq!(engine_fingerprint(e), engine_fingerprint(e2));
        engine_free(e);
        engine_free(e2);
    }
}

#[cfg(test)]
mod integration_tests {
    use crate::engine::Engine;

    /// The full society pipeline works end-to-end: language appears, tribes
    /// form around it, and the collective brains actually shape members.
    #[test]
    fn language_and_tribes_co_emerge() {
        let mut e = Engine::new(42);
        e.tick_n(12000);
        let speakers = e
            .agents
            .iter()
            .filter(|a| a.lexicon.known_count() > 0)
            .count();
        assert!(
            speakers > 0,
            "no agent ever coined or borrowed a single word"
        );
        assert!(!e.tribes.is_empty());
        // Tribes must carry words: the association gate requires language.
        let with_words = e
            .tribes
            .iter()
            .filter(|t| t.lexicon.known_count() > 0)
            .count();
        assert!(with_words > 0, "tribes formed without any language");
    }

    /// Teaching (god tool) measurably accelerates world-model learning.
    #[test]
    fn teach_accelerates_learning() {
        let (mut a, mut b) = (Engine::new(17), Engine::new(17));
        a.tick_n(400);
        b.tick_n(400);
        // teach half of a's population every 200 ticks
        for _ in 0..2 {
            for idx in (0..a.agents.len()).step_by(2) {
                let (x, y) = (a.agents[idx].x, a.agents[idx].y);
                a.god(crate::engine::GOD_TEACH, x, y, 2, 0.0);
            }
            a.tick_n(200);
            b.tick_n(200);
        }
        assert!(
            a.wm_ema <= b.wm_ema + 1e-6,
            "taught engine wm loss {} vs control {}",
            a.wm_ema,
            b.wm_ema
        );
    }
}
