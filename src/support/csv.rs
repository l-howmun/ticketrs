const ZERO_DECIMAL_CURRENCIES: &[&str] = &[
    "BIF", "CLP", "DJF", "GNF", "JPY", "KMF", "KRW", "MGA", "PYG", "RWF", "UGX", "VND", "VUV", "XAF", "XOF", "XPF",
];

pub fn escape_csv(value: &str) -> String {
    // Neutralize spreadsheet formula injection when opened in Excel or Google Sheets.
    let neutralized = match value.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{value}"),
        _ => value.to_owned(),
    };

    if neutralized.contains(',')
        || neutralized.contains('"')
        || neutralized.contains('\n')
        || neutralized.contains('\r')
    {
        format!("\"{}\"", neutralized.replace('"', "\"\""))
    } else {
        neutralized
    }
}

pub fn safe_csv_filename_stem(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if cleaned.is_empty() {
        fallback.to_owned()
    } else {
        cleaned
    }
}

pub fn format_minor_units(amount_sen: i64, currency: &str) -> String {
    let upper = currency.trim().to_ascii_uppercase();
    let sign = if amount_sen < 0 { "-" } else { "" };
    let abs = amount_sen.unsigned_abs();

    if ZERO_DECIMAL_CURRENCIES.contains(&upper.as_str()) {
        format!("{sign}{abs}")
    } else {
        let major = abs / 100;
        let minor = abs % 100;
        format!("{sign}{major}.{minor:02}")
    }
}
