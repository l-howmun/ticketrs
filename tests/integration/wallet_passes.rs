use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use app::http::handlers::{orders, ticket_passes, wallet_passes};
use app::models::{Event, Order, OrderStatus, Ticket, TicketTier, User};
use app::services::ticket_signer;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::url;
use sha1::{Digest, Sha1};

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("{prefix}-{}", laravel::str::ulid()));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct GeneratedWalletFixtures {
    _dir: TempDir,
    ca_cert_path: PathBuf,
    wwdr_cert_path: PathBuf,
    pass_cert_path: PathBuf,
    pass_key_path: PathBuf,
    google_key_pem: String,
    google_pub_path: PathBuf,
    google_sa_json_path: PathBuf,
}

fn run_openssl(args: &[&str]) {
    let output = Command::new("openssl").args(args).output().expect("invoke openssl CLI");
    assert!(
        output.status.success(),
        "openssl {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

fn generate_wallet_fixtures() -> GeneratedWalletFixtures {
    let dir = TempDir::new("ticketrs-wallet-test");
    let p = dir.path();

    let ca_key = p.join("ca-key.pem");
    let ca_cert = p.join("ca.pem");
    let wwdr_key = p.join("wwdr-key.pem");
    let wwdr_csr = p.join("wwdr.csr");
    let wwdr_ext = p.join("wwdr.ext");
    let wwdr_cert = p.join("wwdr.pem");
    let pass_key = p.join("pass-key.pem");
    let pass_csr = p.join("pass.csr");
    let pass_cert = p.join("pass.pem");
    let google_key = p.join("google-key.pem");
    let google_pub = p.join("google-pub.pem");
    let google_sa_json = p.join("google-sa.json");

    run_openssl(&[
        "req",
        "-x509",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-keyout",
        ca_key.to_str().unwrap(),
        "-out",
        ca_cert.to_str().unwrap(),
        "-days",
        "30",
        "-subj",
        "/CN=TicketRS Test Root CA",
    ]);

    fs::write(
        &wwdr_ext,
        "basicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign,cRLSign\n",
    )
    .expect("write wwdr ext");
    run_openssl(&[
        "req",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-keyout",
        wwdr_key.to_str().unwrap(),
        "-out",
        wwdr_csr.to_str().unwrap(),
        "-subj",
        "/CN=TicketRS Test WWDR CA",
    ]);
    run_openssl(&[
        "x509",
        "-req",
        "-in",
        wwdr_csr.to_str().unwrap(),
        "-CA",
        ca_cert.to_str().unwrap(),
        "-CAkey",
        ca_key.to_str().unwrap(),
        "-CAcreateserial",
        "-out",
        wwdr_cert.to_str().unwrap(),
        "-days",
        "30",
        "-extfile",
        wwdr_ext.to_str().unwrap(),
    ]);

    run_openssl(&[
        "req",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-keyout",
        pass_key.to_str().unwrap(),
        "-out",
        pass_csr.to_str().unwrap(),
        "-subj",
        "/CN=pass.com.example.ticketrs/UID=pass.com.example.ticketrs",
    ]);
    run_openssl(&[
        "x509",
        "-req",
        "-in",
        pass_csr.to_str().unwrap(),
        "-CA",
        wwdr_cert.to_str().unwrap(),
        "-CAkey",
        wwdr_key.to_str().unwrap(),
        "-CAcreateserial",
        "-set_serial",
        "0x123456",
        "-out",
        pass_cert.to_str().unwrap(),
        "-days",
        "30",
    ]);

    run_openssl(&[
        "genpkey",
        "-algorithm",
        "RSA",
        "-pkeyopt",
        "rsa_keygen_bits:2048",
        "-out",
        google_key.to_str().unwrap(),
    ]);
    run_openssl(&[
        "pkey",
        "-in",
        google_key.to_str().unwrap(),
        "-pubout",
        "-out",
        google_pub.to_str().unwrap(),
    ]);

    let google_key_pem = fs::read_to_string(&google_key).expect("read google private key");
    let sa_json = json!({
        "client_email": "wallet-sa@ticketrs-test.iam.gserviceaccount.com",
        "private_key": google_key_pem,
    });
    fs::write(&google_sa_json, serde_json::to_string(&sa_json).unwrap()).expect("write google sa json");

    GeneratedWalletFixtures {
        _dir: dir,
        ca_cert_path: ca_cert,
        wwdr_cert_path: wwdr_cert,
        pass_cert_path: pass_cert,
        pass_key_path: pass_key,
        google_key_pem,
        google_pub_path: google_pub,
        google_sa_json_path: google_sa_json,
    }
}

fn parse_store_zip(bytes: &[u8]) -> HashMap<String, Vec<u8>> {
    let mut entries = HashMap::new();
    let mut offset = 0;

    while offset + 4 <= bytes.len() {
        let sig = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        if sig == 0x02014b50 || sig == 0x06054b50 {
            break;
        }
        assert_eq!(sig, 0x04034b50, "expected ZIP local file header signature");

        let method = u16::from_le_bytes(bytes[offset + 8..offset + 10].try_into().unwrap());
        assert_eq!(method, 0, "expected ZIP store method");
        let crc_expected = u32::from_le_bytes(bytes[offset + 14..offset + 18].try_into().unwrap());
        let compressed_size = u32::from_le_bytes(bytes[offset + 18..offset + 22].try_into().unwrap()) as usize;
        let uncompressed_size = u32::from_le_bytes(bytes[offset + 22..offset + 26].try_into().unwrap()) as usize;
        assert_eq!(compressed_size, uncompressed_size);
        let name_len = u16::from_le_bytes(bytes[offset + 26..offset + 28].try_into().unwrap()) as usize;
        let extra_len = u16::from_le_bytes(bytes[offset + 28..offset + 30].try_into().unwrap()) as usize;

        let name_start = offset + 30;
        let data_start = name_start + name_len + extra_len;
        let data_end = data_start + compressed_size;
        let name = String::from_utf8(bytes[name_start..name_start + name_len].to_vec()).expect("utf8 filename");
        let data = bytes[data_start..data_end].to_vec();

        assert_eq!(crc32fast::hash(&data), crc_expected, "CRC mismatch for {name}");
        entries.insert(name, data);
        offset = data_end;
    }

    entries
}

async fn create_ticket(
    owner: &User,
    status: OrderStatus,
    code: &str,
    buyer_email: &str,
    attendee_email: &str,
    transferred: bool,
) -> laravel::Result<(Event, Order, Ticket)> {
    let event = Event::factory().owned_by(owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;
    let order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        buyer_name: "Original Buyer".to_owned(),
        buyer_email: buyer_email.to_owned(),
        status,
        paid_at: (status == OrderStatus::Paid).then(|| laravel::now().timestamp()),
        voided_at: (status == OrderStatus::Voided).then(|| laravel::now().timestamp()),
    })
    .await?;
    let qr_payload = ticket_signer::sign(code, event.id, tier.id);
    let ticket = create!(Ticket::factory() {
        code: code.to_owned(),
        order: &order,
        event: &event,
        ticket_tier: &tier,
        attendee_name: "Aisha Rahman".to_owned(),
        attendee_email: attendee_email.to_owned(),
        qr_payload,
        transferred_at: transferred.then(|| laravel::now().timestamp()),
    })
    .await?;

    Ok((event, order, ticket))
}

#[laravel::test]
async fn wallet_passes_return_404_and_hide_links_when_unconfigured(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let (_event, order, ticket) = create_ticket(
        &owner,
        OrderStatus::Paid,
        "TKT-WOFF01",
        "buyer@example.my",
        "buyer@example.my",
        false,
    )
    .await?;

    let signed_apple = url::signed_route(wallet_passes::apple, &ticket.code)?;
    let signed_google = url::signed_route(wallet_passes::google, &ticket.code)?;
    app.get(signed_apple).await.assert_not_found();
    app.get(signed_google).await.assert_not_found();

    let pass_page = app
        .get(url::signed_route(ticket_passes::show, &ticket.code)?)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(pass_page.prop("appleWalletUrl"), Some(&json!(null)));
    assert_eq!(pass_page.prop("googleWalletUrl"), Some(&json!(null)));

    let order_page = app
        .get(url::signed_route(orders::show, &order)?)
        .await
        .assert_ok()
        .assert_inertia();
    let tickets = order_page.prop("tickets").and_then(|v| v.as_array()).expect("tickets");
    assert_eq!(tickets[0]["apple_wallet_url"], json!(null));
    assert_eq!(tickets[0]["google_wallet_url"], json!(null));

    let doctor_out = app.command("doctor --json").await;
    doctor_out.assert_successful();
    let report: serde_json::Value = serde_json::from_str(doctor_out.output()).expect("doctor JSON");
    let wallet_check = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "wallet_passes")
        .expect("wallet_passes check");
    assert_eq!(wallet_check["status"], json!("pass"));

    Ok(())
}

#[laravel::test]
async fn apple_wallet_pkpass_is_signed_verified_and_enforces_access_and_paid_status() -> laravel::Result<()> {
    let fixtures = generate_wallet_fixtures();
    let app = app::testing::configure()
        .with_env("APPLE_WALLET_PASS_TYPE_ID", "pass.com.example.ticketrs")
        .with_env("APPLE_WALLET_TEAM_ID", "TEAM123456")
        .with_env("APPLE_WALLET_ORGANIZATION_NAME", "TicketRS Hub")
        .with_env("APPLE_WALLET_CERT_PATH", fixtures.pass_cert_path.to_str().unwrap())
        .with_env("APPLE_WALLET_KEY_PATH", fixtures.pass_key_path.to_str().unwrap())
        .with_env("APPLE_WALLET_WWDR_CERT_PATH", fixtures.wwdr_cert_path.to_str().unwrap())
        .create();

    app.scope(async || -> laravel::Result<()> {
        let owner = create!(User::factory() {
            organizer_brand_color: Some("#6366f1".to_owned()),
        })
        .await?;
        let (_event, _order, paid_ticket) = create_ticket(
            &owner,
            OrderStatus::Paid,
            "TKT-WAPL01",
            "paid@example.my",
            "paid@example.my",
            false,
        )
        .await?;
        let (_vevent, _vorder, voided_ticket) = create_ticket(
            &owner,
            OrderStatus::Voided,
            "TKT-WAPL02",
            "void@example.my",
            "void@example.my",
            false,
        )
        .await?;

        // Unsigned request rejected with 403.
        app.get(format!("/passes/{}/apple-wallet.pkpass", paid_ticket.code))
            .await
            .assert_forbidden();

        // Signed voided ticket rejected with 404.
        app.get(url::signed_route(wallet_passes::apple, &voided_ticket.code)?)
            .await
            .assert_not_found();

        // Signed paid ticket returns valid .pkpass ZIP archive.
        let res = app
            .get(url::signed_route(wallet_passes::apple, &paid_ticket.code)?)
            .await;
        res.assert_ok();
        assert_eq!(res.header("content-type"), Some("application/vnd.apple.pkpass"));
        assert_eq!(res.header("cache-control"), Some("private, no-store"));
        assert!(
            res.header("content-disposition")
                .is_some_and(|v| v.contains(".pkpass\""))
        );

        let pkpass_bytes = res.bytes();
        let entries = parse_store_zip(pkpass_bytes);
        for required in ["pass.json", "icon.png", "icon@2x.png", "manifest.json", "signature"] {
            assert!(entries.contains_key(required), "missing {required} in .pkpass");
        }

        // Verify pass.json metadata, QR token, and organizer brand RGB color (#6366f1 -> rgb(99, 102, 241)).
        let pass_json: serde_json::Value = serde_json::from_slice(&entries["pass.json"]).expect("pass.json");
        assert_eq!(pass_json["formatVersion"], json!(1));
        assert_eq!(pass_json["passTypeIdentifier"], json!("pass.com.example.ticketrs"));
        assert_eq!(pass_json["teamIdentifier"], json!("TEAM123456"));
        assert_eq!(pass_json["organizationName"], json!("TicketRS Hub"));
        assert_eq!(pass_json["serialNumber"], json!("TKT-WAPL01"));
        assert_eq!(pass_json["labelColor"], json!("rgb(99, 102, 241)"));
        assert_eq!(pass_json["barcode"]["message"], json!(paid_ticket.qr_payload));
        assert_eq!(pass_json["barcodes"][0]["format"], json!("PKBarcodeFormatQR"));

        // Verify PNG signatures and SHA-1 manifest digests.
        for icon in ["icon.png", "icon@2x.png"] {
            assert_eq!(
                &entries[icon][..8],
                &[137, 80, 78, 71, 13, 10, 26, 10],
                "invalid PNG header for {icon}"
            );
        }
        let manifest: serde_json::Value = serde_json::from_slice(&entries["manifest.json"]).expect("manifest.json");
        for name in ["pass.json", "icon.png", "icon@2x.png"] {
            let expected_sha1 = hex::encode(Sha1::digest(&entries[name]));
            assert_eq!(manifest[name], json!(expected_sha1), "SHA-1 mismatch for {name}");
        }

        // Cryptographically verify detached PKCS#7/CMS signature against CA chain via OpenSSL.
        let verify_dir = TempDir::new("ticketrs-cms-verify");
        let sig_file = verify_dir.path().join("signature");
        let manifest_file = verify_dir.path().join("manifest.json");
        fs::write(&sig_file, &entries["signature"]).expect("write signature");
        fs::write(&manifest_file, &entries["manifest.json"]).expect("write manifest");

        run_openssl(&[
            "cms",
            "-verify",
            "-inform",
            "DER",
            "-in",
            sig_file.to_str().unwrap(),
            "-content",
            manifest_file.to_str().unwrap(),
            "-CAfile",
            fixtures.ca_cert_path.to_str().unwrap(),
            "-purpose",
            "any",
            "-out",
            "/dev/null",
        ]);

        Ok(())
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn google_wallet_jwt_is_signed_verified_and_masks_transferred_tickets() -> laravel::Result<()> {
    let fixtures = generate_wallet_fixtures();
    let app = app::testing::configure()
        .with_env("APP_URL", "https://tickets.example.my")
        .with_env("GOOGLE_WALLET_ISSUER_ID", "3388000000000012345")
        .with_env("GOOGLE_WALLET_CLASS_SUFFIX", "hub_events")
        .with_env(
            "GOOGLE_WALLET_SERVICE_ACCOUNT_JSON_PATH",
            fixtures.google_sa_json_path.to_str().unwrap(),
        )
        .create();

    app.scope(async || -> laravel::Result<()> {
        let owner = create!(User::factory() {
            organizer_brand_color: Some("#0ea5e9".to_owned()),
        })
        .await?;
        let (_event, paid_order, paid_ticket) = create_ticket(
            &owner,
            OrderStatus::Paid,
            "TKT-WGL001",
            "buyer@example.my",
            "buyer@example.my",
            false,
        )
        .await?;
        let (_tevent, transferred_order, _transferred_ticket) = create_ticket(
            &owner,
            OrderStatus::Paid,
            "TKT-WGL002",
            "original@example.my",
            "recipient@example.my",
            true,
        )
        .await?;
        let (_vevent, _vorder, voided_ticket) = create_ticket(
            &owner,
            OrderStatus::Voided,
            "TKT-WGL003",
            "void@example.my",
            "void@example.my",
            false,
        )
        .await?;

        // Unsigned request rejected with 403; voided ticket returns 404.
        app.get(format!("/passes/{}/google-wallet", paid_ticket.code))
            .await
            .assert_forbidden();
        app.get(url::signed_route(wallet_passes::google, &voided_ticket.code)?)
            .await
            .assert_not_found();

        // Paid signed ticket redirects to Google Wallet Save JWT URL.
        let res = app
            .get(url::signed_route(wallet_passes::google, &paid_ticket.code)?)
            .await;
        res.assert_status(StatusCode::FOUND);
        assert_eq!(res.header("cache-control"), Some("private, no-store"));
        let location = res.header("location").expect("Location header");
        let jwt = location
            .strip_prefix("https://pay.google.com/gp/v/save/")
            .expect("Google Wallet save prefix");
        let parts: Vec<&str> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3, "JWT must have 3 dot-separated segments");

        let header: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).expect("header b64")).expect("header JSON");
        let claims: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).expect("claims b64")).expect("claims JSON");
        assert_eq!(header["alg"], json!("RS256"));
        assert_eq!(claims["aud"], json!("google"));
        assert_eq!(claims["typ"], json!("savetowallet"));
        assert_eq!(claims["iss"], json!("wallet-sa@ticketrs-test.iam.gserviceaccount.com"));
        assert_eq!(claims["origins"], json!(["https://tickets.example.my"]));
        assert_eq!(
            claims["payload"]["eventTicketClasses"][0]["id"],
            json!("3388000000000012345.hub_events")
        );
        assert_eq!(
            claims["payload"]["eventTicketClasses"][0]["hexBackgroundColor"],
            json!("#0ea5e9")
        );
        assert_eq!(
            claims["payload"]["eventTicketObjects"][0]["barcode"]["value"],
            json!(paid_ticket.qr_payload)
        );

        // Cryptographically verify RS256 signature with OpenSSL public key.
        let verify_dir = TempDir::new("ticketrs-jwt-verify");
        let msg_path = verify_dir.path().join("msg.txt");
        let sig_path = verify_dir.path().join("sig.bin");
        fs::write(&msg_path, format!("{}.{}", parts[0], parts[1])).expect("write jwt msg");
        fs::write(&sig_path, URL_SAFE_NO_PAD.decode(parts[2]).expect("sig b64")).expect("write jwt sig");
        run_openssl(&[
            "dgst",
            "-sha256",
            "-verify",
            fixtures.google_pub_path.to_str().unwrap(),
            "-signature",
            sig_path.to_str().unwrap(),
            msg_path.to_str().unwrap(),
        ]);

        // Tickets/Show and Orders/Show expose Google Wallet URLs for active tickets and hide them for transferred-away passes.
        let pass_page = app
            .get(url::signed_route(ticket_passes::show, &paid_ticket.code)?)
            .await
            .assert_ok()
            .assert_inertia();
        assert!(
            pass_page
                .prop("googleWalletUrl")
                .and_then(|v| v.as_str())
                .is_some_and(|u| u.contains("/google-wallet?signature="))
        );

        let paid_order_page = app
            .get(url::signed_route(orders::show, &paid_order)?)
            .await
            .assert_ok()
            .assert_inertia();
        let paid_tickets = paid_order_page
            .prop("tickets")
            .and_then(|v| v.as_array())
            .expect("tickets");
        assert!(paid_tickets[0]["google_wallet_url"].is_string());

        let transferred_order_page = app
            .get(url::signed_route(orders::show, &transferred_order)?)
            .await
            .assert_ok()
            .assert_inertia();
        let masked_tickets = transferred_order_page
            .prop("tickets")
            .and_then(|v| v.as_array())
            .expect("tickets");
        assert_eq!(masked_tickets[0]["is_transferred_away"], json!(true));
        assert_eq!(masked_tickets[0]["apple_wallet_url"], json!(null));
        assert_eq!(masked_tickets[0]["google_wallet_url"], json!(null));

        Ok(())
    })
    .await?;

    // Inline email + private key check via doctor passes.
    let inline_app = app::testing::configure()
        .with_env("GOOGLE_WALLET_ISSUER_ID", "3388000000000012345")
        .with_env(
            "GOOGLE_WALLET_SERVICE_ACCOUNT_EMAIL",
            "inline@ticketrs-test.iam.gserviceaccount.com",
        )
        .with_env(
            "GOOGLE_WALLET_PRIVATE_KEY",
            fixtures.google_key_pem.replace('\n', "\\n"),
        )
        .create();
    let inline_doc = inline_app.command("doctor --json").await;
    inline_doc.assert_successful();
    let inline_report: serde_json::Value = serde_json::from_str(inline_doc.output()).expect("doctor JSON");
    let inline_check = inline_report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "wallet_passes")
        .expect("wallet_passes check");
    assert_eq!(inline_check["status"], json!("pass"));
    assert_eq!(inline_check["message"], json!("Enabled: Google Wallet."));

    Ok(())
}

#[laravel::test]
async fn doctor_warns_on_partial_or_invalid_wallet_configuration() -> laravel::Result<()> {
    let partial_app = app::testing::configure()
        .with_env("APPLE_WALLET_PASS_TYPE_ID", "pass.com.example.ticketrs")
        .create();
    let partial_out = partial_app.command("doctor --json").await;
    partial_out.assert_successful();
    let partial_report: serde_json::Value = serde_json::from_str(partial_out.output()).expect("doctor JSON");
    let partial_check = partial_report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "wallet_passes")
        .expect("wallet_passes check");
    assert_eq!(partial_check["status"], json!("warn"));

    let bad_google_app = app::testing::configure()
        .with_env("GOOGLE_WALLET_ISSUER_ID", "3388000000000012345")
        .with_env(
            "GOOGLE_WALLET_SERVICE_ACCOUNT_EMAIL",
            "bad@ticketrs-test.iam.gserviceaccount.com",
        )
        .with_env("GOOGLE_WALLET_PRIVATE_KEY", "not-a-valid-pem-key")
        .create();
    let bad_out = bad_google_app.command("doctor --json").await;
    bad_out.assert_successful();
    let bad_report: serde_json::Value = serde_json::from_str(bad_out.output()).expect("doctor JSON");
    let bad_check = bad_report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "wallet_passes")
        .expect("wallet_passes check");
    assert_eq!(bad_check["status"], json!("warn"));

    Ok(())
}
