use laravel::http::UploadedFile;
use laravel::storage::{self, NotFound};
use laravel::url;
use laravel::validation::InvalidInput;

pub const COVERS_FOLDER: &str = "covers";
pub const PAYMENT_QRS_FOLDER: &str = "payment-qrs";
pub const RECEIPTS_FOLDER: &str = "receipts";
pub const MAX_COVER_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_PAYMENT_QR_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_RECEIPT_BYTES: usize = 5 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Webp,
}

impl ImageFormat {
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }

    pub const fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }
}

pub struct ValidatedImage {
    bytes: Vec<u8>,
    format: ImageFormat,
}

impl ValidatedImage {
    pub async fn store(self, folder: &str) -> laravel::Result<String> {
        if !is_allowed_folder(folder) {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "Disallowed media folder.").into());
        }

        let filename = format!("{}.{}", laravel::str::ulid(), self.format.extension());
        let relative_path = format!("{folder}/{filename}");
        storage::put(&relative_path, self.bytes).await?;

        Ok(relative_path)
    }

    pub async fn store_private(self, folder: &str) -> laravel::Result<String> {
        if folder != RECEIPTS_FOLDER {
            return Err(
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "Disallowed private media folder.").into(),
            );
        }

        let filename = format!("{}.{}", laravel::str::ulid(), self.format.extension());
        let relative_path = format!("{folder}/{filename}");
        storage::put(&relative_path, self.bytes).await?;

        Ok(relative_path)
    }
}

pub async fn validate_uploaded_image(
    file: &UploadedFile,
    max_bytes: usize,
    field: &str,
) -> laravel::Result<ValidatedImage> {
    let max_mb = max_bytes / (1024 * 1024);

    if file.size() == 0 {
        return Err(field_error(field, "Uploaded image file is empty."));
    }

    if file.size() > max_bytes as u64 {
        return Err(field_error(field, format!("Image must be {max_mb} MB or smaller.")));
    }

    let bytes = file.bytes().await?;
    if bytes.is_empty() {
        return Err(field_error(field, "Uploaded image file is empty."));
    }

    if bytes.len() > max_bytes {
        return Err(field_error(field, format!("Image must be {max_mb} MB or smaller.")));
    }

    let Some(format) = detect_image_format(&bytes) else {
        return Err(field_error(field, "Only valid PNG, JPEG, and WebP images are allowed."));
    };

    Ok(ValidatedImage { bytes, format })
}

pub fn detect_image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some(ImageFormat::Png);
    }

    if bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF] {
        return Some(ImageFormat::Jpeg);
    }

    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(ImageFormat::Webp);
    }

    None
}

pub fn validate_media_path(folder: &str, filename: &str) -> Option<(String, &'static str)> {
    if !is_allowed_folder(folder) {
        return None;
    }

    validate_image_filename(folder, filename)
}

pub fn validate_receipt_path(path: &str) -> Option<(String, &'static str)> {
    let (folder, filename) = path.trim().split_once('/')?;
    if folder != RECEIPTS_FOLDER {
        return None;
    }

    validate_image_filename(folder, filename)
}

fn validate_image_filename(folder: &str, filename: &str) -> Option<(String, &'static str)> {
    let (stem, ext) = filename.split_once('.')?;
    if stem.is_empty()
        || stem.len() > 128
        || !stem
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    {
        return None;
    }

    let content_type = match ext {
        "png" => ImageFormat::Png.content_type(),
        "jpg" => ImageFormat::Jpeg.content_type(),
        "webp" => ImageFormat::Webp.content_type(),
        _ => return None,
    };

    Some((format!("{folder}/{filename}"), content_type))
}

pub fn public_url(path: Option<&str>) -> Option<String> {
    let raw = path?.trim();
    let (folder, filename) = raw.split_once('/')?;
    let (validated, _) = validate_media_path(folder, filename)?;

    Some(format!("/media/{validated}"))
}

pub fn absolute_app_url(path: &str) -> String {
    let config = laravel::config();
    let base = config.app.url.trim().trim_end_matches('/');
    if base.is_empty() {
        return url::to(path);
    }

    let trimmed = path.trim_start_matches('/');
    if trimmed.is_empty() {
        base.to_owned()
    } else {
        format!("{base}/{trimmed}")
    }
}

pub async fn duplicate_media(path: Option<&str>) -> laravel::Result<Option<String>> {
    let Some(raw) = path.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let Some((folder, filename)) = raw.split_once('/') else {
        return Ok(None);
    };
    let Some((validated, _)) = validate_media_path(folder, filename) else {
        return Ok(None);
    };
    let Some((_, ext)) = filename.split_once('.') else {
        return Ok(None);
    };

    let duplicated = format!("{folder}/{}.{ext}", laravel::str::ulid());

    match storage::copy(&validated, &duplicated).await {
        Ok(()) => Ok(Some(duplicated)),
        Err(error) if error.is::<NotFound>() => {
            tracing::warn!(path = %validated, "Skipping missing media file during event duplication");
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

pub async fn delete_media(path: Option<&str>) {
    let Some(raw) = path.map(str::trim).filter(|value| !value.is_empty()) else {
        return;
    };
    let Some((folder, filename)) = raw.split_once('/') else {
        return;
    };
    let Some((validated, _)) = validate_media_path(folder, filename) else {
        return;
    };

    if let Err(error) = storage::delete(&validated).await {
        tracing::warn!(path = %validated, error = %error, "Failed to delete stored media file");
    }
}

pub async fn delete_private_media(path: Option<&str>) {
    let Some(raw) = path.map(str::trim).filter(|value| !value.is_empty()) else {
        return;
    };
    let Some((validated, _)) = validate_receipt_path(raw) else {
        return;
    };

    if let Err(error) = storage::delete(&validated).await {
        tracing::warn!(path = %validated, error = %error, "Failed to delete private media file");
    }
}

fn is_allowed_folder(folder: &str) -> bool {
    matches!(folder, COVERS_FOLDER | PAYMENT_QRS_FOLDER)
}

fn field_error(field: &str, message: impl Into<String>) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}
