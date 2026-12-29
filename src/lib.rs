//! Data-only call membership policy. No cryptography, signalling or media transport.
#![forbid(unsafe_code)]
use std::collections::BTreeSet;
#[derive(Debug, PartialEq, Eq)]
pub enum Denial {
    Invalid,
    Unauthorized,
    Stale,
    Pending,
    Duplicate,
    Evidence,
    Exhausted,
}
pub struct Call {
    id: String,
    revision: u64,
    epoch: u64,
    members: BTreeSet<String>,
    invites: BTreeSet<String>,
    pending: bool,
}
/// Must be authenticated by a qualified cryptographic adapter, not supplied by a client.
pub struct Evidence<'a> {
    pub call_id: &'a str,
    pub epoch: u64,
    pub members: &'a BTreeSet<String>,
}
impl Call {
    pub fn new(id: String, members: BTreeSet<String>) -> Result<Self, Denial> {
        if id.trim().is_empty() || members.is_empty() || members.iter().any(|m| m.trim().is_empty())
        {
            return Err(Denial::Invalid);
        }
        Ok(Self {
            id,
            revision: 0,
            epoch: 0,
            members,
            invites: BTreeSet::new(),
            pending: true,
        })
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn members(&self) -> &BTreeSet<String> {
        &self.members
    }
    fn next(&self, expected: u64) -> Result<u64, Denial> {
        if self.revision != expected {
            return Err(Denial::Stale);
        }
        self.revision.checked_add(1).ok_or(Denial::Exhausted)
    }
    pub fn invite(
        &mut self,
        requester: &str,
        target: &str,
        authorized: &BTreeSet<String>,
        expected: u64,
    ) -> Result<(), Denial> {
        let r = self.next(expected)?;
        if self.pending {
            return Err(Denial::Pending);
        }
        if !self.members.is_subset(authorized)
            || !self.members.contains(requester)
            || !authorized.contains(target)
            || target.trim().is_empty()
        {
            return Err(Denial::Unauthorized);
        }
        if self.members.contains(target) || self.invites.contains(target) {
            return Err(Denial::Duplicate);
        }
        self.invites.insert(target.into());
        self.revision = r;
        Ok(())
    }
    pub fn accept(
        &mut self,
        authenticated: &str,
        authorized: &BTreeSet<String>,
        expected: u64,
    ) -> Result<(), Denial> {
        let r = self.next(expected)?;
        if self.pending {
            return Err(Denial::Pending);
        }
        if !self.members.is_subset(authorized)
            || !authorized.contains(authenticated)
            || !self.invites.contains(authenticated)
        {
            return Err(Denial::Unauthorized);
        }
        let epoch = self.epoch.checked_add(1).ok_or(Denial::Exhausted)?;
        self.invites.remove(authenticated);
        self.members.insert(authenticated.into());
        self.epoch = epoch;
        self.pending = true;
        self.revision = r;
        Ok(())
    }
    /// For a trusted authorization adapter only. It must authenticate and authorize revocation.
    pub fn revoke(&mut self, account: &str, expected: u64) -> Result<(), Denial> {
        let r = self.next(expected)?;
        if self.members.contains(account) {
            self.epoch = self.epoch.checked_add(1).ok_or(Denial::Exhausted)?;
            self.members.remove(account);
            self.pending = true;
        } else if !self.invites.contains(account) {
            return Err(Denial::Invalid);
        }
        self.invites.remove(account);
        self.revision = r;
        Ok(())
    }
    fn matches(&self, e: &Evidence<'_>) -> bool {
        e.call_id == self.id && e.epoch == self.epoch && e.members == &self.members
    }
    pub fn verified(&mut self, e: &Evidence<'_>, expected: u64) -> Result<(), Denial> {
        let r = self.next(expected)?;
        if !self.pending || !self.matches(e) || self.members.is_empty() {
            return Err(Denial::Evidence);
        }
        self.pending = false;
        self.revision = r;
        Ok(())
    }
    pub fn media_allowed(
        &self,
        account: &str,
        e: &Evidence<'_>,
        authorized: &BTreeSet<String>,
    ) -> bool {
        !self.pending
            && self.matches(e)
            && self.members.contains(account)
            && self.members.is_subset(authorized)
    }
}
