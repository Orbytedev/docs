mod local;
mod preview;

use std::io::ErrorKind;
use std::net::Ipv4Addr;
use std::path::Path;
use std::pin::pin;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::Router;
use axum::response::Redirect;
use axum::routing::get;
use tokio::net::TcpListener;
use tokio::runtime;

use crate::check::Workspace;
use crate::problem::Problem;
use preview::Preview;

const WRONG_ARGUMENTS: u8 = 2;
const INTERRUPTED: u8 = 130;

pub(crate) fn run(root: &Path, port: u16) -> ExitCode {
    let served = runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| fail(format!("cannot start the server: {error}")))
        .and_then(|runtime| runtime.block_on(serve(root, port)));
    served.unwrap_or_else(|(code, problem)| {
        eprintln!("{problem}");
        ExitCode::from(code)
    })
}

type Failed = (u8, Problem);

fn fail(message: String) -> Failed {
    (1, Problem::error(message))
}

async fn serve(root: &Path, port: u16) -> Result<ExitCode, Failed> {
    let workspace = read(root).map_err(|problem| (WRONG_ARGUMENTS, problem))?;
    let listener = listen(port).await?;
    let address =
        listener.local_addr().map_err(|error| fail(format!("cannot read the port: {error}")))?;

    let mut interrupted = pin!(tokio::signal::ctrl_c());
    let stop = Arc::new(AtomicBool::new(false));
    let stop_building = Arc::clone(&stop);
    let mut building = pin!(async {
        tokio::task::spawn_blocking(move || preview::build(&workspace, &stop_building)).await
    });
    let built = tokio::select! {
        biased;
        _ = &mut interrupted => {
            stop.store(true, Ordering::Relaxed);
            let _ = building.await;
            return Ok(ExitCode::from(INTERRUPTED));
        }
        built = &mut building => built.map_err(|error| fail(format!("cannot build: {error}")))?,
    };

    for problem in &built.problems {
        eprintln!("{problem}");
    }
    for docleaf in &built.not_shown {
        eprintln!("not shown: {docleaf}");
    }
    let Some(Preview { store, addresses, home }) = built.preview else {
        return Err(fail("no docleaf could be built".to_owned()));
    };
    let mut app = docbinder_web::router(store);
    if let Some(home) = home {
        app = Router::new()
            .route("/", get(async move || Redirect::temporary(&home)))
            .fallback_service(app);
    }
    let app = local::only(app, address.port());
    println!("Serving docs at http://{address}/");
    for address in addresses {
        println!("  {address}");
    }

    let code = if built.not_shown.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    tokio::select! {
        served = axum::serve(listener, app) => {
            served.map_err(|error| fail(format!("the server stopped: {error}")))?;
        }
        _ = &mut interrupted => {}
    }
    Ok(code)
}

fn read(root: &Path) -> Result<Workspace, Problem> {
    let cannot_read = |error| Problem::error(format!("cannot read {}: {error}", root.display()));
    let workspace = Workspace::read(root).map_err(cannot_read)?;
    let real_root = root.canonicalize().map_err(cannot_read)?;
    if !workspace.has_config_in(&real_root) {
        let message = format!("{} has no docleaf.yaml or docspace.yaml", root.display());
        return Err(Problem::error(message));
    }
    Ok(workspace)
}

async fn listen(port: u16) -> Result<TcpListener, Failed> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await.map_err(|error| {
        if error.kind() == ErrorKind::AddrInUse {
            let problem = Problem::error(format!("port {port} is already in use"));
            (1, problem.help("choose another one with --port"))
        } else {
            fail(format!("cannot listen on port {port}: {error}"))
        }
    })
}
