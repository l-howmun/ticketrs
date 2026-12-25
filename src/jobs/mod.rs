use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::{db, mail};

use crate::http::handlers::waitlists;
use crate::mail::{EventBroadcastMail, WaitlistAvailableMail};
use crate::models::{Event, EventBroadcast, WaitlistEntry};

#[derive(Queueable)]
pub struct NotifyWaitlistJob {
    pub event_id: i64,
}

#[job(name = "ticketrs.waitlist.notify")]
impl NotifyWaitlistJob {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(event) = Event::find(self.event_id).await? else {
            return Ok(());
        };

        if !event.published {
            return Ok(());
        }

        let remaining = waitlists::total_remaining_for_event(event.id).await?;

        if remaining <= 0 {
            return Ok(());
        }

        let entries = WaitlistEntry::query()
            .filter(WaitlistEntry::event_id.eq(event.id) & WaitlistEntry::notified_at.is_null())
            .order_by(WaitlistEntry::created_at.asc())
            .order_by(WaitlistEntry::id.asc())
            .get()
            .await?;

        let mut last_error: Option<laravel::Error> = None;

        for mut entry in entries {
            let mailable = WaitlistAvailableMail::for_entry(&entry, &event)?;
            match mail::to((entry.email.as_str(), entry.name.as_str()))
                .send(mailable)
                .await
            {
                Ok(_) => {
                    let now_ts = laravel::now().timestamp();
                    update!(entry {
                        notified_at: Some(now_ts),
                    })
                    .await?;
                }
                Err(error) => {
                    tracing::error!(
                        event_id = event.id,
                        waitlist_entry_id = entry.id,
                        email = entry.email.as_str(),
                        %error,
                        "Failed to send waitlist notification email"
                    );
                    last_error = Some(error);
                }
            }
        }

        if let Some(error) = last_error {
            return Err(error);
        }

        Ok(())
    }
}

#[derive(Queueable)]
pub struct SendEventBroadcastJob {
    pub broadcast_id: i64,
}

#[job(name = "ticketrs.broadcast.send")]
impl SendEventBroadcastJob {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(broadcast) = EventBroadcast::find(self.broadcast_id).await? else {
            return Ok(());
        };

        if broadcast.sent_at.is_some() {
            return Ok(());
        }

        let Some(event) = Event::find(broadcast.event_id).await? else {
            return Ok(());
        };

        let recipients = EventBroadcast::recipient_emails(event.id).await?;
        let now_ts = laravel::now().timestamp();

        if recipients.is_empty() {
            db::query!(
                "UPDATE event_broadcasts
                 SET recipient_count = 0, sent_at = {now_ts}, updated_at = {now_ts}
                 WHERE id = {broadcast.id} AND sent_at IS NULL"
            )
            .update()
            .await?;

            return Ok(());
        }

        let mut sent_count = 0_i32;
        let mut last_error: Option<laravel::Error> = None;

        for email in &recipients {
            let mailable = EventBroadcastMail::for_broadcast(&broadcast, &event)?;
            match mail::to(email.as_str()).send(mailable).await {
                Ok(_) => sent_count += 1,
                Err(error) => {
                    tracing::error!(
                        event_id = event.id,
                        broadcast_id = broadcast.id,
                        email = email.as_str(),
                        %error,
                        "Failed to send event broadcast email"
                    );
                    last_error = Some(error);
                }
            }
        }

        // Only retry the whole job when nothing went out; once any email succeeds, mark sent to avoid duplicates.
        if sent_count == 0
            && let Some(error) = last_error
        {
            return Err(error);
        }

        let finished_ts = laravel::now().timestamp();
        db::query!(
            "UPDATE event_broadcasts
             SET recipient_count = {sent_count}, sent_at = {finished_ts}, updated_at = {finished_ts}
             WHERE id = {broadcast.id} AND sent_at IS NULL"
        )
        .update()
        .await?;

        Ok(())
    }
}

#[derive(Queueable)]
pub struct SendEventRemindersJob {
    pub event_id: i64,
}

#[job(name = "ticketrs.reminders.send", unique_for = 10.minutes())]
impl SendEventRemindersJob {
    fn unique_id(&self) -> i64 {
        self.event_id
    }

    pub async fn handle(self) -> laravel::Result<()> {
        crate::actions::reminders::send_event_reminders(self.event_id).await?;
        Ok(())
    }
}

#[derive(Queueable)]
pub struct DeliverWebhookJob {
    pub delivery_id: i64,
}

#[job(
    name = "ticketrs.webhooks.deliver",
    tries = 4,
    backoff = [10.seconds(), 60.seconds(), 300.seconds()],
    timeout = 20.seconds(),
)]
impl DeliverWebhookJob {
    pub async fn handle(self) -> laravel::Result<()> {
        crate::actions::webhooks::deliver_by_id(self.delivery_id).await
    }
}
