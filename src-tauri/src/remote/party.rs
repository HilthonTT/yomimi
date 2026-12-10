use std::sync::Mutex;

use yomimi_core::PartyState;

#[derive(Default)]
pub struct Party {
    state: Mutex<Option<PartyState>>,
}

impl Party {
    pub fn get(&self) -> Option<PartyState> {
        self.state.lock().unwrap().clone()
    }

    pub fn set(&self, state: Option<PartyState>) {
        *self.state.lock().unwrap() = state;
    }

    pub fn update(&self, host: &str, f: impl FnOnce(&mut PartyState)) -> Option<PartyState> {
        let mut guard = self.state.lock().unwrap();
        let party = guard.as_mut().filter(|p| p.host == host)?;
        f(party);
        Some(party.clone())
    }
}
