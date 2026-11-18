//! Puertos de Ferimenty (docs/14 §3.5 salientes, §3.6 entrantes). Solo traits y DTOs.

pub mod dto;
pub mod inbound;
pub mod out;

pub use dto::*;
pub use inbound::*;
pub use out::*;

#[cfg(test)]
mod tests;
