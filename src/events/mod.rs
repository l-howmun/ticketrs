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
}

#[derive(Event)]
pub struct TicketTransferred {
    pub transfer_id: i64,
}
