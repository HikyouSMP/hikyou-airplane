pub mod auth;
mod content;
mod game;
pub mod groups;
mod management;

// The single command registry and generated permissions share these module names.
pub use content::{
    history as mod_history, lifecycle as mod_lifecycle, mods, templates as mod_templates,
};
pub use game::{java, launch, library, profiles, versions};
pub use management::{cache, crash, reports, settings, system};
