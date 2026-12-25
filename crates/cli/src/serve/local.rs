use axum::Router;
use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::IntoResponse;

pub(super) fn only(app: Router, port: u16) -> Router {
    app.layer(middleware::from_fn(move |request: Request, next: Next| async move {
        let host = request.headers().get(header::HOST).and_then(|host| host.to_str().ok());
        if host.is_some_and(|host| is_this_machine(host, port)) {
            next.run(request).await
        } else {
            let message = format!("docs serve only answers http://127.0.0.1:{port}/\n");
            (StatusCode::FORBIDDEN, message).into_response()
        }
    }))
}

fn is_this_machine(host: &str, port: u16) -> bool {
    let (name, asked) = match host.rsplit_once(':') {
        Some((name, asked)) => (name, asked.parse().ok()),
        None => (host, Some(80)),
    };
    asked == Some(port) && (name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost"))
}
