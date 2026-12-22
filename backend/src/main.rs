#[tokio::main]
async fn main() -> anyhow::Result<()> {
    blog_backend::run_server().await
}
