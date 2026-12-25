use tauri::{AppHandle, Emitter, State};
use yomimi_core::{PartyState, PlaybackSession, RemoteStatus};

use crate::AppState;
use crate::error::{Result, err};

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[tauri::command]
pub async fn remote_status(app: AppHandle) -> Result<RemoteStatus> {
    Ok(crate::remote::status(&app).await)
}

#[tauri::command]
pub async fn remote_set_password(app: AppHandle, password: String) -> Result<RemoteStatus> {
    crate::remote::set_password(&app, &password).await?;
    Ok(crate::remote::status(&app).await)
}

#[tauri::command]
pub async fn remote_sign_out_all(app: AppHandle) -> Result<RemoteStatus> {
    crate::remote::sign_out_all(&app);
    Ok(crate::remote::status(&app).await)
}

#[tauri::command]
pub async fn party_state(state: State<'_, AppState>) -> Result<Option<PartyState>> {
    Ok(state.remote.party.get())
}

#[tauri::command]
pub async fn party_start(
    app: AppHandle,
    state: State<'_, AppState>,
    host: String,
    session: PlaybackSession,
    position: f64,
) -> Result<PartyState> {
    if session.external.is_some() {
        return err("Watch parties need the built-in player.");
    }
    let status = crate::remote::status(&app).await;
    if !status.running {
        return err("Turn on remote access in Settings so others can join from their browser.");
    }
    let session = crate::remote::restore(&state, session)?;
    let party = PartyState {
        id: uuid::Uuid::new_v4().simple().to_string()[..6].to_string(),
        host,
        session: PlaybackSession {
            party: false,
            ..session
        },
        playing: true,
        position,
        at: now_ms(),
    };
    state.remote.party.set(Some(party.clone()));
    let _ = app.emit("party-state", Some(&party));
    Ok(party)
}

#[tauri::command]
pub async fn party_sync(
    app: AppHandle,
    state: State<'_, AppState>,
    host: String,
    playing: bool,
    position: f64,
) -> Result<()> {
    let updated = state.remote.party.update(&host, |p| {
        p.playing = playing;
        p.position = position;
        p.at = now_ms();
    });
    if let Some(p) = updated {
        let _ = app.emit("party-state", Some(&p));
    }
    Ok(())
}

#[tauri::command]
pub async fn party_stop(app: AppHandle, state: State<'_, AppState>, host: String) -> Result<()> {
    if state.remote.party.get().is_some_and(|p| p.host == host) {
        state.remote.party.set(None);
        let _ = app.emit("party-state", None::<PartyState>);
    }
    Ok(())
}
