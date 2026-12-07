//! A small in-memory inventory and order service.

pub mod error;
pub mod model;
pub mod parse;
pub mod pricing;
pub mod reports;
pub mod service;
pub mod storage;
pub mod validate;

/// Version string printed by the command line tool.
pub const VERSION: &str = "0.1.0";
