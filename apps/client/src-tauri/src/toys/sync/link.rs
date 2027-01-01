use tauri::AppHandle;
use tokio::sync::mpsc;

use crate::relay::{LinkCommand, Listener, Next};

struct Group {
    app: AppHandle,
    generation: u64,
    token: String
}

impl Listener for Group {
    fn hello(&self) -> String {
        super::hello(&self.app, self.generation, &self.token)
    }

    fn connecting(&self) {
        super::connecting(&self.app, self.generation);
    }

    fn lost(&self, _opened: bool) -> Next {
        super::lost(&self.app, self.generation)
    }

    fn on_text(&self, text: &str) -> Next {
        super::on_text(&self.app, self.generation, text)
    }
}

pub fn spawn(app: AppHandle, generation: u64, url: String, token: String) -> mpsc::UnboundedSender<LinkCommand> {
    crate::relay::spawn(url, Group { app, generation, token })
}
