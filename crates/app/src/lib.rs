//! Application services: library persistence, discovery, and message dispatch.

#![forbid(unsafe_code)]

mod covers;
pub mod library;
pub mod scan;
mod service;

pub use service::Service;
