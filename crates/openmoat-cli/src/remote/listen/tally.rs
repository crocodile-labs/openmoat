//! Approvals of a call that needs more than one approver (ADR-181), kept
//! by the running listener until as many different allowed approvers as
//! the settings ask for approved it. Only then is one signed answer
//! written, naming them all; the guard counts them again before it uses
//! it. Nothing here is written to disk: a listener that restarts starts
//! counting again, and a channel that relays answers gives the earlier
//! ones again on its next poll.

use std::collections::HashMap;

#[derive(Debug, Default)]
pub struct Tally(HashMap<String, Vec<String>>);

impl Tally {
    /// Count `who`'s approval of request `id`. Once `needed` different
    /// approvers approved it, the others (in the order they approved) and
    /// the request is forgotten here; `None` while fewer did. The same
    /// approver twice counts once.
    pub fn approve(&mut self, id: &str, who: &str, needed: u8) -> Option<Vec<String>> {
        let so_far = self.0.entry(id.to_owned()).or_default();
        if !so_far.iter().any(|a| a == who) {
            so_far.push(who.to_owned());
        }
        if so_far.len() < usize::from(needed.max(1)) {
            return None;
        }
        let mut others = self.0.remove(id).unwrap_or_default();
        others.retain(|a| a != who);
        Some(others)
    }

    /// How many different approvers approved request `id` so far.
    pub fn count(&self, id: &str) -> usize {
        self.0.get(id).map_or(0, Vec::len)
    }

    /// Forget request `id`: answered, denied or expired.
    pub fn forget(&mut self, id: &str) {
        self.0.remove(id);
    }
}

#[cfg(test)]
mod tests {
    use super::Tally;

    #[test]
    fn one_approver_is_enough_when_one_is_needed() {
        let mut tally = Tally::default();
        assert_eq!(tally.approve("r", "c:a", 1), Some(Vec::new()));
        assert_eq!(tally.count("r"), 0);
    }

    #[test]
    fn two_different_approvers_are_needed_for_four_eyes() {
        let mut tally = Tally::default();
        assert_eq!(tally.approve("r", "c:a", 2), None);
        // The same person again is still one approver.
        assert_eq!(tally.approve("r", "c:a", 2), None);
        assert_eq!(tally.count("r"), 1);
        // Another request's approval counts for that request only.
        assert_eq!(tally.approve("other", "c:b", 2), None);
        assert_eq!(tally.approve("r", "c:b", 2), Some(vec!["c:a".to_owned()]));
        assert_eq!(tally.count("r"), 0, "forgotten once answered");
    }

    #[test]
    fn a_forgotten_request_starts_again() {
        let mut tally = Tally::default();
        assert_eq!(tally.approve("r", "c:a", 2), None);
        tally.forget("r");
        assert_eq!(tally.approve("r", "c:b", 2), None);
    }
}
