//! Shared non-injected memory layout constants for local-area weather control.

/// Pixel width of one map tile in Craft The World.
pub const TILE_PX: f32 = 16.0;

/// Offsets inside an active Precipitation emitter object (Rain or Snow):
/// - +0x14 (f32): left bound X (pixels) of particle emission area
/// - +0x18 (f32): right bound X (pixels) of particle emission area
/// - +0x1C (f32): base fall-speed factor (Rain default 300.0, Snow default 60.0)
/// - +0x38 (f32): emission height factor (Rain default 1200.0, Snow default 100.0)
pub const PRECIP_LEFT_X: u32 = 0x14;
pub const PRECIP_RIGHT_X: u32 = 0x18;
