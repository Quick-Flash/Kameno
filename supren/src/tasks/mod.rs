pub mod display;
pub mod main_loop;
pub mod mcp23017;

// Re-export commonly used types for convenience
pub use display::{DisplayChannel, display_task};
pub use main_loop::main_loop_task;
pub use mcp23017::mcp23017_task;
