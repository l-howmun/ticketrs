mod approve_user;
mod create_user;
mod db_backup;
mod doctor;
mod expire_holds;
mod make_admin;
mod reset_password;
mod send_reminders;
pub mod serve;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("tickets:expire-holds").every_minute();
    schedule.command("tickets:send-reminders").every_fifteen_minutes();
    schedule.command("workflow:recover").every_five_minutes();
    schedule.command("workflow:prune").daily();
}
