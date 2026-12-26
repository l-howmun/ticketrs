use laravel::cookie::Cookie;
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::support::i18n;

#[laravel::input]
#[validate(anyone)]
pub struct UpdateLocaleInput {
    #[validate(required, max_length(16))]
    pub locale: String,
}

pub async fn update(Valid(form): Valid<UpdateLocaleInput>) -> laravel::Result<Redirect> {
    let Some(normalized) = i18n::normalize_supported_locale(&form.locale) else {
        invalid!(locale => lang::get!("Unsupported language selection."));
    };

    lang::set_locale(&normalized);

    Ok(Redirect::back().with_cookie(Cookie::new(i18n::LOCALE_COOKIE, normalized).forever()))
}
