use laravel::console::{Console, command};

use crate::actions::reminders;

/// Queue automated 24-hour pre-event reminder emails for upcoming published events.
#[command("tickets:send-reminders")]
async fn send_reminders(console: &mut Console) -> laravel::Result<()> {
    let dispatched = reminders::dispatch_due_reminders().await?;

    console.line(format!("Queued reminder job(s) for {dispatched} upcoming event(s)."));

    Ok(())
}
