use crate::StoreError;

pub(crate) enum Failure {
    NotFound,
    Broken(String),
}

impl From<StoreError> for Failure {
    fn from(error: StoreError) -> Self {
        Self::Broken(error.to_string())
    }
}
