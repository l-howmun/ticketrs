use laravel::db;
use laravel::model::create;
use serde_json::{Value, json};

use crate::jobs::DeliverWebhookJob;
use crate::models::{Event, WebhookDelivery, WebhookDeliveryStatus, WebhookEndpoint, WebhookEventType};
use crate::services::webhooks as webhook_service;

pub async fn enqueue_event_webhooks(
    event_id: i64,
    event_type: WebhookEventType,
    data: Value,
) -> laravel::Result<usize> {
    let endpoints: Vec<WebhookEndpoint> = WebhookEndpoint::query()
        .filter(WebhookEndpoint::event_id.eq(event_id) & WebhookEndpoint::is_active.eq(true))
        .get()
        .await?
        .into_iter()
        .filter(|endpoint| endpoint.subscribes_to(event_type))
        .collect();

    if endpoints.is_empty() {
        return Ok(0);
    }

    let now_iso = laravel::now().timestamp().to_string();
    let mut queued = 0_usize;

    for endpoint in endpoints {
        let delivery_id = format!("whd_{}", laravel::str::ulid());
        let envelope = json!({
            "id": delivery_id,
            "event": event_type.as_str(),
            "occurred_at": now_iso,
            "event_id": event_id,
            "data": data,
        });
        let payload_json = serde_json::to_string(&envelope)?;

        let delivery = create!(WebhookDelivery {
            webhook_endpoint_id: endpoint.id,
            event_id,
            delivery_id,
            event_type: event_type.as_str().to_owned(),
            payload_json,
            status: WebhookDeliveryStatus::Pending,
            attempts: 0_i32,
        })
        .await?;

        DeliverWebhookJob {
            delivery_id: delivery.id,
        }
        .dispatch()
        .await?;

        queued += 1;
    }

    Ok(queued)
}

pub async fn enqueue_test_ping(endpoint: &WebhookEndpoint, event: &Event) -> laravel::Result<WebhookDelivery> {
    let delivery_id = format!("whd_{}", laravel::str::ulid());
    let now_iso = laravel::now().timestamp().to_string();
    let envelope = json!({
        "id": delivery_id,
        "event": WebhookEventType::WebhookTest.as_str(),
        "occurred_at": now_iso,
        "event_id": event.id,
        "data": {
            "event_slug": event.slug,
            "event_title": event.title,
            "endpoint_id": endpoint.id,
            "message": "Test webhook ping from TicketRS",
        },
    });
    let payload_json = serde_json::to_string(&envelope)?;

    let delivery = create!(WebhookDelivery {
        webhook_endpoint_id: endpoint.id,
        event_id: event.id,
        delivery_id,
        event_type: WebhookEventType::WebhookTest.as_str().to_owned(),
        payload_json,
        status: WebhookDeliveryStatus::Pending,
        attempts: 0_i32,
    })
    .await?;

    DeliverWebhookJob {
        delivery_id: delivery.id,
    }
    .dispatch()
    .await?;

    Ok(delivery)
}

pub async fn redeliver(delivery: &WebhookDelivery) -> laravel::Result<()> {
    let now_ts = laravel::now().timestamp();
    db::query!(
        "UPDATE webhook_deliveries
         SET status = 'pending', error_message = NULL, updated_at = {now_ts}
         WHERE id = {delivery.id}"
    )
    .update()
    .await?;

    DeliverWebhookJob {
        delivery_id: delivery.id,
    }
    .dispatch()
    .await?;

    Ok(())
}

pub async fn deliver_by_id(delivery_id: i64) -> laravel::Result<()> {
    let Some(delivery) = WebhookDelivery::find(delivery_id).await? else {
        return Ok(());
    };

    if delivery.status == WebhookDeliveryStatus::Delivered {
        return Ok(());
    }

    let now_ts = laravel::now().timestamp();
    let Some(endpoint) = WebhookEndpoint::find(delivery.webhook_endpoint_id).await? else {
        db::query!(
            "UPDATE webhook_deliveries
             SET status = 'failed',
                 attempts = attempts + 1,
                 error_message = 'Webhook endpoint was deleted.',
                 last_attempted_at = {now_ts},
                 updated_at = {now_ts}
             WHERE id = {delivery.id}"
        )
        .update()
        .await?;
        return Ok(());
    };

    if let Err(reason) = webhook_service::validate_webhook_url(&endpoint.url) {
        let message = reason.to_owned();
        db::query!(
            "UPDATE webhook_deliveries
             SET status = 'failed',
                 attempts = attempts + 1,
                 error_message = {message},
                 last_attempted_at = {now_ts},
                 updated_at = {now_ts}
             WHERE id = {delivery.id}"
        )
        .update()
        .await?;
        return Ok(());
    }

    match webhook_service::post_signed_webhook(
        &endpoint.url,
        endpoint.signing_secret.as_str(),
        &delivery.event_type,
        &delivery.delivery_id,
        &delivery.payload_json,
    )
    .await
    {
        Ok((status, excerpt)) if (200..300).contains(&status) => {
            let status_code = i32::from(status);
            db::query!(
                "UPDATE webhook_deliveries
                 SET status = 'delivered',
                     attempts = attempts + 1,
                     response_status = {status_code},
                     response_excerpt = {excerpt},
                     error_message = NULL,
                     last_attempted_at = {now_ts},
                     delivered_at = {now_ts},
                     updated_at = {now_ts}
                 WHERE id = {delivery.id}"
            )
            .update()
            .await?;
            Ok(())
        }
        Ok((status, excerpt)) => {
            let status_code = i32::from(status);
            let message = format!("Endpoint returned HTTP {status}");
            db::query!(
                "UPDATE webhook_deliveries
                 SET status = 'failed',
                     attempts = attempts + 1,
                     response_status = {status_code},
                     response_excerpt = {excerpt},
                     error_message = {message},
                     last_attempted_at = {now_ts},
                     updated_at = {now_ts}
                 WHERE id = {delivery.id}"
            )
            .update()
            .await?;
            Err(laravel::Error::msg(message))
        }
        Err(err) => {
            db::query!(
                "UPDATE webhook_deliveries
                 SET status = 'failed',
                     attempts = attempts + 1,
                     response_status = NULL,
                     error_message = {err},
                     last_attempted_at = {now_ts},
                     updated_at = {now_ts}
                 WHERE id = {delivery.id}"
            )
            .update()
            .await?;
            Err(laravel::Error::msg(err))
        }
    }
}
