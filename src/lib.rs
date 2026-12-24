#![recursion_limit = "512"]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::undocumented_unsafe_blocks,
        clippy::indexing_slicing,
        clippy::string_slice,
        clippy::clone_on_ref_ptr
    )
)]

pub mod cache;
pub mod config;
pub mod error;
pub mod fetch;
pub mod graphql;
pub mod metrics;
pub mod middleware;
pub mod model;
pub mod providers;
pub mod routes;
pub mod state;
pub mod util;
