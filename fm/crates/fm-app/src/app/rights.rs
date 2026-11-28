//! What to offer: hints from the person's rights, for showing or hiding a control. The server decides; these only keep the screen honest.
use fm_client::Device;
use fm_domain::Action;
use fm_rights::{decide, Resource, Role};

/// May the person draw a Gebiet somewhere (as Admin anywhere, as Lead in their Gruppe)?
pub fn may_draw(device: &Device, now: u64) -> bool {
    device_roles(device, now).any(|r| matches!(r, Role::Owner | Role::Admin | Role::Lead))
}

/// May the person run the Aktion (Gruppen, everyone's rights)?
pub fn may_run_aktion(device: &Device, now: u64) -> bool {
    let me = device.me();
    let frame = device.aktion();
    decide(&me.access, now, Action::ManageAktion, &Resource::aktion(&frame.org, &frame.aktion)).is_allowed()
}

/// May the person hand out rights (invite, take away)?
pub fn may_manage_people(device: &Device, now: u64) -> bool {
    device_roles(device, now).any(|r| !r.may_hand_out().is_empty())
}

fn device_roles(device: &Device, now: u64) -> impl Iterator<Item = Role> + '_ {
    device.me().access.active(now).map(|g| g.role)
}
