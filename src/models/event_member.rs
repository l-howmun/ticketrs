use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Event, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EventMemberRole {
    Manager,
    Finance,
    Checkin,
}

impl EventMemberRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manager => "manager",
            Self::Finance => "finance",
            Self::Checkin => "checkin",
        }
    }

    pub fn can_manage_event(self) -> bool {
        matches!(self, Self::Manager)
    }

    pub fn can_manage_finance(self) -> bool {
        matches!(self, Self::Manager | Self::Finance)
    }

    pub fn can_scan(self) -> bool {
        true
    }
}

#[model]
pub struct EventMember {
    pub id: i64,
    pub event_id: i64,
    pub user_id: i64,
    pub role: EventMemberRole,
    pub invited_by_user_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EventMemberView {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub email: String,
    pub role: EventMemberRole,
    pub created_at: String,
}

#[factory(EventMember)]
pub struct EventMemberFactory;

impl EventMemberFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<EventMember> {
        create!(EventMember {
            event: Event::factory(),
            user: User::factory(),
            role: EventMemberRole::Checkin,
            invited_by_user_id: None::<i64>,
        })
    }

    pub fn for_event(self, event: &Event) -> Self {
        let event_id = event.id;
        self.state(move |member, _| member.event_id(event_id))
    }

    pub fn for_user(self, user: &User) -> Self {
        let user_id = user.id;
        self.state(move |member, _| member.user_id(user_id))
    }

    pub fn role(self, role: EventMemberRole) -> Self {
        self.state(move |member, _| member.role(role))
    }
}
