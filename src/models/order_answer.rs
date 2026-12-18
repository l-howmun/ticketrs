use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{EventQuestion, Order};

#[model]
pub struct OrderAnswer {
    pub id: i64,
    pub order_id: i64,
    pub event_question_id: Option<i64>,
    pub question_label: String,
    pub answer_value: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub event_question: BelongsTo<Option<EventQuestion>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OrderAnswerView {
    pub id: i64,
    pub event_question_id: Option<i64>,
    pub question_label: String,
    pub answer_value: String,
}

impl From<&OrderAnswer> for OrderAnswerView {
    fn from(answer: &OrderAnswer) -> Self {
        Self {
            id: answer.id,
            event_question_id: answer.event_question_id,
            question_label: answer.question_label.clone(),
            answer_value: answer.answer_value.clone(),
        }
    }
}
