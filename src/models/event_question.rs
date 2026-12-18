use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Event;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum QuestionFieldType {
    Text,
    Select,
    Checkbox,
}

#[model]
pub struct EventQuestion {
    pub id: i64,
    pub event_id: i64,
    pub label: String,
    pub field_type: QuestionFieldType,
    pub options_json: Option<String>,
    #[default]
    pub is_required: bool,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
}

impl EventQuestion {
    pub fn options(&self) -> Vec<String> {
        self.options_json
            .as_deref()
            .and_then(|raw| serde_json::from_str::<Vec<String>>(raw).ok())
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct EventQuestionView {
    pub id: i64,
    pub label: String,
    pub field_type: QuestionFieldType,
    pub options: Vec<String>,
    pub is_required: bool,
    pub sort_order: i32,
}

impl From<EventQuestion> for EventQuestionView {
    fn from(question: EventQuestion) -> Self {
        let options = question.options();
        Self {
            id: question.id,
            label: question.label,
            field_type: question.field_type,
            options,
            is_required: question.is_required,
            sort_order: question.sort_order,
        }
    }
}

#[factory(EventQuestion)]
pub struct EventQuestionFactory;

impl EventQuestionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<EventQuestion> {
        create!(EventQuestion {
            event: Event::factory(),
            label: "Dietary requirement".to_owned(),
            field_type: QuestionFieldType::Text,
            options_json: None::<String>,
            is_required: false,
            sort_order: 0_i32,
        })
    }

    pub fn required(self) -> Self {
        self.state(|question, _| question.is_required(true))
    }

    pub fn select(self, options: Vec<&str>) -> Self {
        let json = serde_json::to_string(&options).expect("serializable options");
        self.state(move |question, _| {
            question
                .field_type(QuestionFieldType::Select)
                .options_json(Some(json.clone()))
        })
    }

    pub fn checkbox(self) -> Self {
        self.state(|question, _| {
            question
                .field_type(QuestionFieldType::Checkbox)
                .options_json(None::<String>)
        })
    }
}
