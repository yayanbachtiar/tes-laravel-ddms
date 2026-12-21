//! Katalog Peralatan Kantor — versi Rust.
//!
//! Arsitektur berlapis ala clean architecture:
//! - [`domain`]: entitas, error domain, aturan murni, dan kontrak repository.
//! - [`usecase`]: logika bisnis (auth, sesi, peralatan) dan port.
//! - [`infrastructure`]: implementasi SQL, bcrypt, dan logging terstruktur.
//! - [`delivery`]: lapisan HTTP (router, middleware, handler, template).

pub mod config;
pub mod delivery;
pub mod domain;
pub mod infrastructure;
pub mod usecase;

#[cfg(test)]
mod tests;
