use tauri::AppHandle;
use tokio::sync::mpsc;

use super::{After, Status};
pub use crate::relay::LinkCommand;
use crate::relay::{Listener, Next};

struct Remote {
    app: AppHandle,
    id: String,
    generation: u64,
    auth: String
}

impl Listener for Remote {
    fn hello(&self) -> String {
        self.auth.clone()
    }

    fn connecting(&self) {
        super::set_status(&self.app, &self.id, self.generation, Status::Connecting);
    }

    fn lost(&self, _opened: bool) -> Next {
        super::set_status(&self.app, &self.id, self.generation, Status::Lost);
        Next::Continue
    }

    fn on_text(&self, text: &str) -> Next {
        match super::on_message(&self.app, &self.id, self.generation, text) {
            After::Continue => Next::Continue,
            After::Again => Next::Again,
            After::Stop(status) => {
                super::set_status(&self.app, &self.id, self.generation, status);
                Next::Stop(status.retry_after())
            }
        }
    }
}

pub fn spawn(app: AppHandle, id: String, generation: u64, url: String, auth: String) -> mpsc::UnboundedSender<LinkCommand> {
    crate::relay::spawn(url, Remote { app, id, generation, auth })
}
