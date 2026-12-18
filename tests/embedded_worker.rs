use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use app::config::ticketing::Ticketing;
use app::console::serve::{BackoffPolicy, ChildSpec, EmbeddedSupervisor, SupervisorOptions, embedded_children};
use laravel::config::Env;
use laravel::config::queue::Queue;
use laravel::process::{self, Invocation};
use laravel::testing::prelude::*;
use tokio::sync::watch;

fn app_with_clean_env(vars: &[(&str, &str)]) -> Application {
    app::configure()
        .replace_env(Env::from_iter(vars.iter().copied()))
        .create()
}

#[laravel::test]
fn ticketing_config_enables_embedded_worker_and_scheduler_by_default() {
    let app = app_with_clean_env(&[]);
    let ticketing = app.config().section::<Ticketing>();

    assert!(ticketing.embedded_worker);
    assert!(ticketing.embedded_scheduler);
    assert!(ticketing.embedded_scheduler_enabled());
    assert_eq!(ticketing.worker_sleep, 3);
    assert_eq!(ticketing.worker_concurrency, 1);
    assert_eq!(ticketing.effective_worker_concurrency(), 1);
}

#[laravel::test]
fn ticketing_config_respects_embedded_worker_and_scheduler_env_overrides() {
    let disabled = app_with_clean_env(&[
        ("TICKET_EMBEDDED_WORKER", "false"),
        ("TICKET_EMBEDDED_SCHEDULER", "true"),
    ]);
    let disabled_cfg = disabled.config().section::<Ticketing>();
    assert!(!disabled_cfg.embedded_worker);
    assert!(disabled_cfg.embedded_scheduler);
    assert!(!disabled_cfg.embedded_scheduler_enabled());

    let worker_only = app_with_clean_env(&[
        ("TICKET_EMBEDDED_WORKER", "true"),
        ("TICKET_EMBEDDED_SCHEDULER", "false"),
        ("TICKET_WORKER_SLEEP", "5"),
        ("TICKET_WORKER_CONCURRENCY", "4"),
    ]);
    let worker_only_cfg = worker_only.config().section::<Ticketing>();
    assert!(worker_only_cfg.embedded_worker);
    assert!(!worker_only_cfg.embedded_scheduler_enabled());
    assert_eq!(worker_only_cfg.worker_sleep, 5);
    assert_eq!(worker_only_cfg.effective_worker_concurrency(), 4);

    let clamped = app_with_clean_env(&[("TICKET_WORKER_CONCURRENCY", "0")]);
    assert_eq!(
        clamped.config().section::<Ticketing>().effective_worker_concurrency(),
        1
    );
}

#[laravel::test]
fn embedded_children_builds_expected_specs_for_flags_and_queue_drivers() {
    let app = app_with_clean_env(&[("QUEUE_CONNECTION", "database")]);
    let ticketing = app.config().section::<Ticketing>();
    let db_queue = &app.config().queue;

    assert_eq!(
        embedded_children(ticketing, db_queue, false, false),
        vec![
            ChildSpec {
                name: "queue:work",
                args: vec![
                    "queue:work".to_owned(),
                    "--no-interaction".to_owned(),
                    "--sleep".to_owned(),
                    "3".to_owned(),
                    "--concurrency".to_owned(),
                    "1".to_owned(),
                ],
            },
            ChildSpec {
                name: "schedule:work",
                args: vec!["schedule:work".to_owned(), "--no-interaction".to_owned()],
            },
        ]
    );

    assert!(embedded_children(ticketing, db_queue, true, false).is_empty());

    let no_scheduler = embedded_children(ticketing, db_queue, false, true);
    assert_eq!(no_scheduler.len(), 1);
    assert_eq!(no_scheduler[0].name, "queue:work");

    let disabled_app = app_with_clean_env(&[("TICKET_EMBEDDED_WORKER", "false")]);
    assert!(embedded_children(disabled_app.config().section::<Ticketing>(), db_queue, false, false).is_empty());

    let sync_queue = Queue::from_env(&Env::from_iter([("QUEUE_CONNECTION", "sync")]));
    let sync_children = embedded_children(ticketing, &sync_queue, false, false);
    assert_eq!(sync_children.len(), 1);
    assert_eq!(sync_children[0].name, "schedule:work");
}

#[laravel::test]
fn backoff_policy_doubles_up_to_cap_and_resets_after_healthy_uptime() {
    let policy = BackoffPolicy::default();
    let mut current = policy.initial;
    let mut delays = Vec::new();

    for _ in 0..7 {
        let (delay, next) = policy.next_delay(current, Duration::from_millis(500));
        delays.push(delay);
        current = next;
    }

    assert_eq!(
        delays,
        vec![
            Duration::from_secs(1),
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(8),
            Duration::from_secs(16),
            Duration::from_secs(30),
            Duration::from_secs(30),
        ]
    );

    let (reset_delay, after_reset) = policy.next_delay(current, Duration::from_secs(60));
    assert_eq!(reset_delay, Duration::from_secs(1));
    assert_eq!(after_reset, Duration::from_secs(2));
}

#[laravel::test]
async fn supervisor_spawns_worker_and_scheduler_with_anti_recursion_env(_app: Application) {
    let (stop_tx, stop_rx) = watch::channel(false);
    let started = Arc::new(AtomicUsize::new(0));
    let started_ref = Arc::clone(&started);
    let stop_for_fake = stop_tx.clone();

    let processes = process::fake().with("/app/ticketrs *", move |_: &Invocation| {
        if started_ref.fetch_add(1, Ordering::SeqCst) + 1 >= 2 {
            stop_for_fake.send_replace(true);
        }
        process::result().output("ready\n")
    });

    let app = app_with_clean_env(&[
        ("QUEUE_CONNECTION", "database"),
        ("TICKET_WORKER_SLEEP", "2"),
        ("TICKET_WORKER_CONCURRENCY", "3"),
    ]);
    let children = embedded_children(app.config().section::<Ticketing>(), &app.config().queue, false, false);

    let supervisor = EmbeddedSupervisor::spawn_with_stop(
        PathBuf::from("/app/ticketrs"),
        children,
        SupervisorOptions {
            backoff: BackoffPolicy {
                initial: Duration::from_millis(20),
                max: Duration::from_millis(100),
                reset_after: Duration::from_secs(60),
            },
            grace: Duration::from_secs(5),
            forward_output: false,
        },
        stop_tx,
        stop_rx,
    );

    supervisor.wait().await;

    processes.assert_ran_where(|invocation| {
        invocation.program() == OsStr::new("/app/ticketrs")
            && invocation.arguments() == ["queue:work", "--no-interaction", "--sleep", "2", "--concurrency", "3"]
            && invocation.timeout().is_none()
            && invocation.env("TICKET_EMBEDDED_WORKER") == Some(OsStr::new("false"))
            && invocation.env("TICKET_EMBEDDED_SCHEDULER") == Some(OsStr::new("false"))
    });

    processes.assert_ran_where(|invocation| {
        invocation.program() == OsStr::new("/app/ticketrs")
            && invocation.arguments() == ["schedule:work", "--no-interaction"]
            && invocation.timeout().is_none()
            && invocation.env("TICKET_EMBEDDED_WORKER") == Some(OsStr::new("false"))
            && invocation.env("TICKET_EMBEDDED_SCHEDULER") == Some(OsStr::new("false"))
    });
}

#[laravel::test]
async fn supervisor_restarts_crashed_and_unstartable_processes_until_stopped(_app: Application) {
    let (stop_tx, stop_rx) = watch::channel(false);
    let attempts = Arc::new(AtomicUsize::new(0));
    let attempts_ref = Arc::clone(&attempts);
    let stop_for_fake = stop_tx.clone();

    let processes = process::fake().with("/app/ticketrs queue:work *", move |_: &Invocation| {
        match attempts_ref.fetch_add(1, Ordering::SeqCst) {
            0 => process::result().exit_code(1).error_output("worker panicked\n"),
            1 => process::result().failed_to_start(io::ErrorKind::NotFound),
            _ => {
                stop_for_fake.send_replace(true);
                process::result().output("restarted cleanly\n")
            }
        }
    });

    let children = vec![ChildSpec {
        name: "queue:work",
        args: vec!["queue:work".to_owned(), "--no-interaction".to_owned()],
    }];

    let supervisor = EmbeddedSupervisor::spawn_with_stop(
        PathBuf::from("/app/ticketrs"),
        children,
        SupervisorOptions {
            backoff: BackoffPolicy {
                initial: Duration::from_millis(5),
                max: Duration::from_millis(20),
                reset_after: Duration::from_secs(60),
            },
            grace: Duration::from_secs(5),
            forward_output: false,
        },
        stop_tx,
        stop_rx,
    );

    supervisor.wait().await;

    assert_eq!(attempts.load(Ordering::SeqCst), 3);
    processes.assert_ran_times("/app/ticketrs queue:work --no-interaction", 3);
}

#[laravel::test]
async fn supervisor_spawns_nothing_when_disabled_or_already_stopped(_app: Application) {
    let processes = process::fake().prevent_stray_processes();

    let empty = EmbeddedSupervisor::spawn(PathBuf::from("/app/ticketrs"), Vec::new(), SupervisorOptions::default());
    empty.shutdown().await;

    let (stop_tx, stop_rx) = watch::channel(true);
    let pre_stopped = EmbeddedSupervisor::spawn_with_stop(
        PathBuf::from("/app/ticketrs"),
        vec![ChildSpec {
            name: "queue:work",
            args: vec!["queue:work".to_owned()],
        }],
        SupervisorOptions::default(),
        stop_tx,
        stop_rx,
    );
    pre_stopped.wait().await;

    processes.assert_nothing_ran();
}

#[laravel::test]
async fn serve_command_registers_worker_flags_and_guards_test_environment(app: Application) {
    let cli = laravel::console::commands();
    let serve = cli.find_subcommand("serve").expect("serve command is registered");
    let flag_names: Vec<&str> = serve.get_arguments().filter_map(|arg| arg.get_long()).collect();

    assert!(flag_names.contains(&"host"));
    assert!(flag_names.contains(&"port"));
    assert!(flag_names.contains(&"no-worker"));
    assert!(flag_names.contains(&"no-scheduler"));

    app.command("serve")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("the `serve` command requires the application's binary");
}
