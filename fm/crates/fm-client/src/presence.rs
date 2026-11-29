//! Being out with a Lauf (Plan 064 N5): the device says which Lauf the person is in, so that the others see who is out. The server keeps it
//! per connection and tells only what `fm_domain::judge::may_join` allows; the device says it again after every reconnect.
use crate::device::{Device, Do, Link};
use fm_protocol::ClientMsg;

impl Device {
    /// The person is out with this Lauf, or with none: the others see it. Said at once while the feed runs, and again after every reconnect
    /// (the server forgets it with the connection). Whether the person may be in it is the server's to say (`fm_domain::judge::may_join`): it
    /// tells nobody otherwise.
    pub fn join(&mut self, lauf: Option<fm_domain::LaufId>) -> Vec<Do> {
        if self.lauf == lauf {
            return Vec::new();
        }
        self.lauf = lauf.clone();
        if self.link == Link::Live {
            vec![Do::Send(ClientMsg::Presence { lauf })]
        } else {
            Vec::new()
        }
    }

    /// Start the feed from what the device holds, and say again which Lauf the person is out with.
    pub(crate) fn subscribe(&self) -> Vec<Do> {
        let mut out = vec![Do::Send(ClientMsg::Subscribe { since: Some(self.base.cursor) })];
        if self.lauf.is_some() {
            out.push(Do::Send(ClientMsg::Presence { lauf: self.lauf.clone() }));
        }
        out
    }
}
