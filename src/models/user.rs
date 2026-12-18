use laravel::auth::social::Provider;
use laravel::auth::{Authenticatable, RememberToken};
use laravel::crypt::Encrypted;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: Option<PasswordHash>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub provider: Option<Provider>,
    pub provider_id: Option<String>,
    pub avatar: Option<String>,
    #[default]
    pub is_admin: bool,
    #[default]
    pub default_payment_provider: String,
    pub payment_instructions: Option<String>,
    pub payment_qr_path: Option<String>,
    #[serde(skip)]
    pub payment_gateway_secret: Option<Encrypted<String>>,
    #[serde(skip)]
    pub stripe_secret_key: Option<Encrypted<String>>,
    #[serde(skip)]
    pub stripe_webhook_secret: Option<Encrypted<String>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
            provider: None::<Provider>,
            provider_id: None::<String>,
            avatar: None::<String>,
            is_admin: false,
            default_payment_provider: "manual_qr".to_owned(),
            payment_instructions: None::<String>,
            payment_qr_path: None::<String>,
            payment_gateway_secret: None::<String>,
            stripe_secret_key: None::<String>,
            stripe_webhook_secret: None::<String>,
        })
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.is_admin(true))
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
