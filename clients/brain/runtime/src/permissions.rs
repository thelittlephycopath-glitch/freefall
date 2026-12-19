//! Explicit, least-privilege capabilities for computer-control operations.

use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability {
    ScreenRead, Microphone, KeyboardInput, PointerInput, FileRead, FileWrite,
    AppControl, BrowserControl, TerminalExecution, ClipboardRead, ClipboardWrite,
    SystemSettings, ProcessControl,
}

impl Capability {
    pub fn requires_confirmation(self) -> bool {
        matches!(self, Self::FileWrite | Self::AppControl | Self::TerminalExecution
            | Self::ClipboardWrite | Self::SystemSettings | Self::ProcessControl)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approval { NotRequested, Pending, Granted, Denied }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision { Allow, Confirm, Deny }

#[derive(Debug, Default, Clone)]
pub struct PermissionSet { granted: BTreeSet<Capability> }

impl PermissionSet {
    pub fn grant(&mut self, capability: Capability) { self.granted.insert(capability); }
    pub fn revoke(&mut self, capability: Capability) { self.granted.remove(&capability); }
    pub fn contains(&self, capability: Capability) -> bool { self.granted.contains(&capability) }
    pub fn granted(&self) -> impl Iterator<Item = Capability> + '_ { self.granted.iter().copied() }
    pub fn authorize(&self, capability: Capability, approval: Approval) -> PermissionDecision {
        if !self.contains(capability) || approval == Approval::Denied { return PermissionDecision::Deny; }
        if capability.requires_confirmation() && approval != Approval::Granted { return PermissionDecision::Confirm; }
        PermissionDecision::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permissions_require_explicit_grants() {
        let mut permissions = PermissionSet::default();
        assert_eq!(permissions.authorize(Capability::ScreenRead, Approval::Granted), PermissionDecision::Deny);
        permissions.grant(Capability::ScreenRead);
        assert_eq!(permissions.authorize(Capability::ScreenRead, Approval::NotRequested), PermissionDecision::Allow);
    }
    #[test]
    fn sensitive_capabilities_require_per_action_approval() {
        let mut permissions = PermissionSet::default();
        permissions.grant(Capability::FileWrite);
        assert_eq!(permissions.authorize(Capability::FileWrite, Approval::Pending), PermissionDecision::Confirm);
        assert_eq!(permissions.authorize(Capability::FileWrite, Approval::Granted), PermissionDecision::Allow);
        assert_eq!(permissions.authorize(Capability::FileWrite, Approval::Denied), PermissionDecision::Deny);
    }
}
