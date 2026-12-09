//! The commands the frontend calls.
//!
//! Each command is two functions. The `*_impl` function takes the database,
//! the clock and the time zone as arguments and is what the tests call. The
//! wrapper in the `cmd` module of each file is the Tauri command: it locks the
//! database and reads the clock and the time zone — the only place in the app
//! that does. Commands contain no rules; those live in `stund-core`.

pub mod catalog;
pub mod entries;
pub mod export;
pub mod snapshot;
pub mod tidig;
pub mod timer;
