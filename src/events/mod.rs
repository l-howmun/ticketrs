use laravel::event::Event;

#[derive(Event)]
pub struct OrderPaid {
    pub order_id: i64,
}

#[derive(Event)]
pub struct OrderVoided {
    pub order_id: i64,
}

#[derive(Event)]
pub struct TicketCheckedIn {
    pub ticket_id: i64,
    pub event_session_id: Option<i64>,
    pub session_name: Option<String>,
    pub checked_in_at: laravel::time::Timestamp,
}

#[derive(Event)]
pub struct TicketTransferred {
    pub transfer_id: i64,
}
