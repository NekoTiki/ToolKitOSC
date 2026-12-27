//! The panel's pages, one per button in the bar. A new page is a file here and a line in `all`.
mod activity;
mod avatars;
mod body;
mod controls;
mod devices;
mod overlay;
mod recorder;
mod remote;
mod users;

use egui::Ui;

use super::Cx;
use crate::wrist::protocol::State;
#[cfg(test)]
pub use avatars::DOUBLE_PRESS;
#[cfg(test)]
pub use controls::FIRE_HOLD;
pub use remote::shown_value;

pub trait Page {
    /// Its button in the bar.
    fn icon(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx);
    fn badge(&self, _state: &State) -> usize {
        0
    }
    fn shown(&self, _state: &State) -> bool {
        true
    }
    /// The bar was pressed: back to how the page starts.
    fn leave(&mut self) {}
}

/// The pages in the bar, left to right. The first one shows at start.
pub fn all() -> Vec<Box<dyn Page>> {
    vec![Box::new(controls::Controls::default()), Box::new(users::Users::default()), Box::new(devices::Devices::default()), Box::new(remote::Remote::default()), Box::new(avatars::Avatars::default()), Box::new(activity::Activity::default()), Box::new(overlay::Overlay::default())]
}
