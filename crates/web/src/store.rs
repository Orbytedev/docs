use std::future::Future;
use std::sync::Arc;

use docbinder_model::Sha256;

use crate::Site;

pub type StoreError = Box<dyn std::error::Error + Send + Sync>;

/// Where the published docspaces and docleaf packages come from.
pub trait Store: Send + Sync + 'static {
    /// What is published now. It is asked for on every request.
    fn site(&self) -> impl Future<Output = Result<Arc<Site>, StoreError>> + Send;

    /// A file of the package whose `manifest.json` has the hash `package`, or
    /// `None` when there is no such file.
    fn file(
        &self,
        package: &Sha256,
        path: &str,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, StoreError>> + Send;

    /// Called for each link on `page` that opens nothing.
    fn broken_link(&self, page: &str, problem: &str) {
        eprintln!("broken link on {page}: {problem}");
    }
}
