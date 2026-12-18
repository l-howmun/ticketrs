use laravel::http::header;
use laravel::prelude::*;
use laravel::storage::{self, NotFound};

use crate::support::media;

pub async fn show(Params((folder, filename)): Params<(String, String)>) -> laravel::Result<impl IntoResponse> {
    let Some((relative_path, content_type)) = media::validate_media_path(&folder, &filename) else {
        return Err(laravel::abort(404));
    };

    let bytes = match storage::get(&relative_path).await {
        Ok(bytes) => bytes,
        Err(error) if error.is::<NotFound>() => return Err(laravel::abort(404)),
        Err(error) => return Err(error),
    };

    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        bytes,
    ))
}
