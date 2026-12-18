use laravel::event::Event;

#[derive(Event)]
pub struct OrderPaid {
    pub order_id: i64,
}
