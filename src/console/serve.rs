use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use laravel::config::Section;
use laravel::config::app::Environment;
use laravel::config::queue::{ConnectionConfig, Queue};
use laravel::console::{Console, command};
use laravel::process::{Output, OutputKind, Process};
use laravel::stream::StreamExt;
use laravel::{Application, ErrorContext as _, task};
use tokio::sync::watch;

use crate::config::ticketing::Ticketing;

/// Serve the application, supervising the embedded queue worker and scheduler unless disabled.
#[command("serve", long_running)]
async fn serve(
    /// The address to listen on, instead of the server configuration's.
    #[arg(long, value_name = "ADDRESS")]
    host: Option<String>,
    /// The port to listen on, instead of the server configuration's.
    #[arg(long, value_name = "PORT")]
    port: Option<u16>,
    /// Run only the HTTP server without spawning the embedded queue worker or scheduler.
    #[arg(long)]
    no_worker: bool,
    /// Disable the embedded scheduler while keeping the embedded queue worker enabled.
    #[arg(long)]
    no_scheduler: bool,
    app: &Application,
    ticketing: Section<Ticketing>,
    console: &mut Console,
) -> laravel::Result<u8> {
    if matches!(app.config().app.env, Environment::Testing) {
        console.error(
            "the `serve` command requires the application's binary; use HTTP requests to test the application in-process",
        );

        return Ok(1);
    }

    let host = host.unwrap_or_else(|| app.config().server.host.clone());
    let port = port.unwrap_or_else(|| app.config().server.port);

    // Boot before spawning child processes so startup failures exit cleanly without starting workers...
    app.boot().await?;

    let children = embedded_children(&ticketing, &app.config().queue, no_worker, no_scheduler);

    if ticketing.embedded_worker && !no_worker && !queue_needs_worker(&app.config().queue) {
        console.info(format!(
            "Skipping embedded `queue:work` for queue connection `{}` (sync/discard driver).",
            app.config().queue.default
        ));
    }

    if children.is_empty() {
        app.clone()
            .serve((host.as_str(), port))
            .await
            .with_context(|| format!("failed to serve on `{host}:{port}`"))?;

        return Ok(0);
    }

    let shutdown = console.trap_shutdown()?;
    let exe = std::env::current_exe().context("failed to locate the current executable")?;
    let grace = Duration::from(app.config().server.shutdown_timeout);

    let names: Vec<&str> = children.iter().map(|spec| spec.name).collect();
    console.info(format!("Supervising embedded process(es): {}.", names.join(", ")));

    let supervisor = EmbeddedSupervisor::spawn(
        exe,
        children,
        SupervisorOptions {
            backoff: BackoffPolicy::default(),
            grace,
            forward_output: true,
        },
    );

    let stop_handle = supervisor.stop_handle();
    let shutdown_bridge = task::spawn(async move {
        shutdown.wait().await;
        stop_handle.send_replace(true);
    });

    let served = app.clone().serve((host.as_str(), port)).await;

    shutdown_bridge.abort();
    supervisor.shutdown().await;

    served.with_context(|| format!("failed to serve on `{host}:{port}`"))?;

    Ok(0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildSpec {
    pub name: &'static str,
    pub args: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackoffPolicy {
    pub initial: Duration,
    pub max: Duration,
    pub reset_after: Duration,
}

impl Default for BackoffPolicy {
    fn default() -> Self {
        Self {
            initial: Duration::from_secs(1),
            max: Duration::from_secs(30),
            reset_after: Duration::from_secs(60),
        }
    }
}

impl BackoffPolicy {
    pub fn next_delay(self, current: Duration, uptime: Duration) -> (Duration, Duration) {
        let delay = if uptime >= self.reset_after {
            self.initial
        } else {
            current.min(self.max)
        };
        let next = delay.saturating_mul(2).min(self.max);

        (delay, next)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SupervisorOptions {
    pub backoff: BackoffPolicy,
    pub grace: Duration,
    pub forward_output: bool,
}

impl Default for SupervisorOptions {
    fn default() -> Self {
        Self {
            backoff: BackoffPolicy::default(),
            grace: Duration::from_secs(20),
            forward_output: true,
        }
    }
}

pub fn queue_needs_worker(queue: &Queue) -> bool {
    !matches!(
        queue.connections.get(&queue.default),
        Some(ConnectionConfig::Sync | ConnectionConfig::Discard)
    )
}

pub fn embedded_children(ticketing: &Ticketing, queue: &Queue, no_worker: bool, no_scheduler: bool) -> Vec<ChildSpec> {
    if no_worker || !ticketing.embedded_worker {
        return Vec::new();
    }

    let mut children = Vec::new();

    if queue_needs_worker(queue) {
        children.push(ChildSpec {
            name: "queue:work",
            args: vec![
                "queue:work".to_owned(),
                "--no-interaction".to_owned(),
                "--sleep".to_owned(),
                ticketing.worker_sleep.to_string(),
                "--concurrency".to_owned(),
                ticketing.effective_worker_concurrency().to_string(),
            ],
        });
    }

    if !no_scheduler && ticketing.embedded_scheduler_enabled() {
        children.push(ChildSpec {
            name: "schedule:work",
            args: vec!["schedule:work".to_owned(), "--no-interaction".to_owned()],
        });
    }

    children
}

pub struct EmbeddedSupervisor {
    stop: watch::Sender<bool>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl EmbeddedSupervisor {
    pub fn spawn(exe: PathBuf, children: Vec<ChildSpec>, options: SupervisorOptions) -> Self {
        let (stop, stop_rx) = watch::channel(false);
        Self::spawn_with_stop(exe, children, options, stop, stop_rx)
    }

    pub fn spawn_with_stop(
        exe: PathBuf,
        children: Vec<ChildSpec>,
        options: SupervisorOptions,
        stop: watch::Sender<bool>,
        stop_rx: watch::Receiver<bool>,
    ) -> Self {
        let tasks = children
            .into_iter()
            .map(|spec| {
                let exe = exe.clone();
                let rx = stop_rx.clone();
                task::spawn(async move { supervise_child(exe, spec, rx, options).await })
            })
            .collect();

        Self { stop, tasks }
    }

    pub fn stop_handle(&self) -> watch::Sender<bool> {
        self.stop.clone()
    }

    pub fn request_stop(&self) {
        self.stop.send_replace(true);
    }

    pub async fn wait(self) {
        for handle in self.tasks {
            let _ = handle.await;
        }
    }

    pub async fn shutdown(self) {
        self.request_stop();
        self.wait().await;
    }
}

async fn supervise_child(exe: PathBuf, spec: ChildSpec, mut stop: watch::Receiver<bool>, options: SupervisorOptions) {
    let mut current_backoff = options.backoff.initial;

    while !*stop.borrow() {
        let started = Instant::now();
        let mut command = Vec::with_capacity(spec.args.len() + 1);
        command.push(OsString::from(&exe));
        command.extend(spec.args.iter().map(OsString::from));

        let mut process = Process::new(command)
            .forever()
            .quietly()
            // Defense in depth: child processes must never recursively spawn embedded workers...
            .env("TICKET_EMBEDDED_WORKER", "false")
            .env("TICKET_EMBEDDED_SCHEDULER", "false");

        if options.forward_output {
            process = process.on_output(forward_child_output);
        }

        let mut child = match process.start() {
            Ok(child) => child,
            Err(error) => {
                let (delay, next) = options.backoff.next_delay(current_backoff, Duration::ZERO);
                current_backoff = next;
                tracing::error!(
                    process = spec.name,
                    %error,
                    restart_in_ms = delay.as_millis() as u64,
                    "Failed to start embedded process; retrying after backoff",
                );

                if wait_or_stop(delay, &mut stop).await {
                    break;
                }
                continue;
            }
        };

        tracing::info!(process = spec.name, pid = child.id(), "Started embedded process");

        // Drain the chunks channel to detect natural process exit while keeping `child` owned for graceful `stop()`...
        let mut chunks = child.chunks();
        let exited_naturally = loop {
            task::select! {
                biased;
                changed = stop.changed() => {
                    if changed.is_err() || *stop.borrow() {
                        break false;
                    }
                }
                chunk = chunks.next() => {
                    if chunk.is_none() {
                        break true;
                    }
                }
            }
        };

        drop(chunks);

        if !exited_naturally {
            tracing::info!(
                process = spec.name,
                grace_ms = options.grace.as_millis() as u64,
                "Stopping embedded process gracefully",
            );

            match child.stop(options.grace).await {
                Ok(result) => tracing::info!(
                    process = spec.name,
                    exit_code = result.exit_code(),
                    "Embedded process stopped",
                ),
                Err(error) => tracing::warn!(
                    process = spec.name,
                    %error,
                    "Embedded process stopped with error",
                ),
            }
            break;
        }

        let uptime = started.elapsed();
        let outcome = child.wait().await;
        if *stop.borrow() {
            break;
        }

        let (delay, next) = options.backoff.next_delay(current_backoff, uptime);
        current_backoff = next;

        match outcome {
            Ok(result) if result.successful() => tracing::info!(
                process = spec.name,
                restart_in_ms = delay.as_millis() as u64,
                "Embedded process exited cleanly; restarting",
            ),
            Ok(result) => tracing::warn!(
                process = spec.name,
                exit_code = result.exit_code(),
                restart_in_ms = delay.as_millis() as u64,
                "Embedded process exited unexpectedly; restarting",
            ),
            Err(error) => tracing::warn!(
                process = spec.name,
                %error,
                restart_in_ms = delay.as_millis() as u64,
                "Embedded process failed; restarting",
            ),
        }

        if wait_or_stop(delay, &mut stop).await {
            break;
        }
    }
}

async fn wait_or_stop(delay: Duration, stop: &mut watch::Receiver<bool>) -> bool {
    if *stop.borrow() {
        return true;
    }

    if delay.is_zero() {
        return *stop.borrow();
    }

    task::select! {
        biased;
        changed = stop.changed() => changed.is_err() || *stop.borrow(),
        () = task::sleep(delay) => *stop.borrow(),
    }
}

fn forward_child_output(output: &Output) {
    match output.kind() {
        OutputKind::Stdout => {
            let mut stdout = io::stdout().lock();
            let _ = stdout.write_all(output.bytes());
            let _ = stdout.flush();
        }
        OutputKind::Stderr => {
            let mut stderr = io::stderr().lock();
            let _ = stderr.write_all(output.bytes());
            let _ = stderr.flush();
        }
    }
}
