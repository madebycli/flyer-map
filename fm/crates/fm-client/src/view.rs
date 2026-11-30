//! What the person sees: the confirmed copy with the pending edits laid over it.
use crate::{
    device::{Device, Link},
    stored::{StoredBase, StoredOutbox},
};
use fm_domain::{GebietId, Key, Mark, Notiz, Sheet, Status, Tally, World};
use fm_protocol::Online;
use fm_rights::Action;

impl Device {
    /// The Lauf the person is out with on this device, while it is under way.
    pub fn lauf(&self) -> Option<&fm_domain::LaufId> {
        self.lauf.as_ref().filter(|l| self.seen.laeufe.get(*l).is_some_and(|x| x.status == fm_domain::LaufStatus::Active))
    }
    /// The world, with this device's pending commands judged ahead.
    pub fn world(&self) -> &World {
        &self.seen
    }
    /// Who the device works for, with the rights the server last told it.
    pub fn me(&self) -> &fm_domain::Caller {
        &self.me
    }
    /// The Aktion.
    pub fn aktion(&self) -> &fm_domain::Frame {
        &self.frame
    }
    /// The position of the log the confirmed copy has reached.
    pub fn cursor(&self) -> u64 {
        self.base.cursor
    }
    /// Is the feed running?
    pub fn is_live(&self) -> bool {
        self.link == Link::Live
    }
    /// Who is there.
    pub fn online(&self) -> &[Online] {
        &self.online
    }
    /// What is to be stored at once whenever [`crate::Do::SaveOutbox`] is said.
    pub fn outbox(&self) -> &StoredOutbox {
        &self.out
    }
    /// What is to be stored soon after [`crate::Do::SaveBase`] is said.
    pub fn base(&self) -> &StoredBase {
        &self.base
    }

    /// Edits of this device the server has not answered yet (gathered or sent).
    pub fn waiting(&self) -> usize {
        self.out.marks.values().map(|m| m.len()).sum::<usize>() + self.out.notes.len() + self.out.queue.len() + self.out.inflight.len()
    }

    /// How many things the host was asked to fetch and has not brought.
    pub fn asking(&self) -> usize {
        self.asked.len()
    }

    /// May the person do this in that Gebiet (as far as the device knows)? For offering or greying out; the server decides.
    /// May the person be in this Lauf (the rule the server asks before it tells the others)?
    pub fn may_join(&self, lauf: &fm_domain::LaufId, now: u64) -> bool {
        fm_domain::judge::may_join(&self.seen, &self.ctx(now), lauf).is_ok()
    }
    pub fn may(&self, action: Action, gebiet: &GebietId, now: u64) -> bool {
        let cx = self.ctx(now);
        self.seen.gebiet(gebiet).is_some_and(|g| cx.may(action, g))
    }

    /// The status of a house or street piece as the person sees it now.
    pub fn status(&self, gebiet: &GebietId, key: &Key) -> Status {
        let confirmed = self.base.sheets.get(gebiet).and_then(|s| s.marks.get(key));
        let pending = self.overlay.marks.get(gebiet).and_then(|m| m.get(key));
        match (confirmed, pending) {
            (Some(c), Some(p)) if c.op >= p.op => c.status,
            (_, Some(p)) => p.status,
            (Some(c), None) => c.status,
            (None, None) => Status::Open,
        }
    }

    /// The marks and notes of an opened Gebiet with the pending edits laid over them; `None` while the sheet is not held.
    pub fn sheet(&self, gebiet: &GebietId) -> Option<Sheet> {
        let mut sheet = self.base.sheets.get(gebiet)?.clone();
        let by = &self.me.principal;
        for mark in self.overlay.marks.get(gebiet).into_iter().flat_map(|m| m.values()) {
            sheet.put_mark(&mark.key, Mark { status: mark.status, op: mark.op.clone(), by: by.clone(), removed: false });
        }
        for n in self.overlay.notes.values().filter(|n| &n.gebiet == gebiet) {
            let (flag, text, pin) = if n.deleted { (None, String::new(), None) } else { (n.flag, n.text.clone(), n.pin.clone()) };
            sheet.put_note(Notiz {
                id: n.id.clone(),
                key: n.key.clone(),
                gebiet: n.gebiet.clone(),
                flag,
                text,
                rev: n.rev.clone(),
                deleted: n.deleted,
                by: by.clone(),
                pin,
            });
        }
        Some(sheet)
    }

    /// How far a Gebiet is: counted from its sheet when that is held (pending edits included), else as the server last said.
    pub fn tally(&self, gebiet: &GebietId) -> Tally {
        self.sheet(gebiet).map(|s| s.tally()).or_else(|| self.base.tallies.get(gebiet).copied()).unwrap_or_default()
    }
}
