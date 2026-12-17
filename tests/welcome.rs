use laravel::testing::prelude::*;

#[laravel::test]
async fn the_events_home_page_renders(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/Index")
        .has("events");
}
