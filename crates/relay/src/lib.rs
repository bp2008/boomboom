//! The relay server. It lists games, and passes messages on between each host and its guests. It
//! knows nothing about the game itself, so it works for every version of it.
#![forbid(unsafe_code)]

mod relay;
mod serve;
mod settings;

pub use relay::Relay;
pub use serve::{Server, ask_stats, describe};
pub use settings::Settings;
