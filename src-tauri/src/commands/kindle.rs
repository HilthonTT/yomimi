use tauri::State;
use yomimi_engine::kindle::{self, SECRET};

use crate::AppState;
use crate::error::Result;

#[tauri::command]
pub async fn kindle_has_password(state: State<'_, AppState>) -> Result<bool> {
    Ok(kindle::password(&state.paths.data).await.is_some())
}

/// Saves the password of the email account that sends the books. An empty one removes it.
#[tauri::command]
pub async fn kindle_set_password(state: State<'_, AppState>, password: String) -> Result<()> {
    match password.trim() {
        "" => crate::token::clear_secret(&state.paths.data, SECRET).await,
        p => crate::token::save_secret(&state.paths.data, SECRET, p).await?,
    }
    Ok(())
}

/// Signs in to the mail server without sending anything.
#[tauri::command]
pub async fn kindle_test(state: State<'_, AppState>) -> Result<()> {
    state.check_online().await?;
    let settings = state.settings().await.kindle;
    Ok(kindle::test(&state.paths.data, &settings).await?)
}
