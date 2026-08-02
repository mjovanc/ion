use ion_protocol::{AppResult, ApplicationError, ProviderLocality};

#[derive(Debug, Clone, Copy, Default)]
pub struct PolicyGuard;

impl PolicyGuard {
    pub const fn authorize_model(&self, locality: ProviderLocality) -> AppResult<()> {
        match locality {
            ProviderLocality::LocalLoopback => Ok(()),
            ProviderLocality::Remote => Err(ApplicationError::ModelConnectionDenied),
        }
    }
}
