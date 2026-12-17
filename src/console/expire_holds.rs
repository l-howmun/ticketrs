use laravel::console::{Console, command};

use crate::actions::orders;

/// Release any expired pending ticket holds back into tier inventory...
#[command("tickets:expire-holds")]
async fn expire_holds(console: &mut Console) -> laravel::Result<()> {
    let released = orders::release_all_expired().await?;

    console.line(format!("Released {released} expired ticket hold(s)."));

    Ok(())
}
