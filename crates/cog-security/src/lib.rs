use cog_protocol::{
    AppResult, ApplicationError, OutboundOperationKind, PolicyCheckOutcome, PolicyCheckSummary,
    ProviderLocality, QualityPolicy,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OutboundOperation {
    ModelRequest { locality: ProviderLocality },
    SearchRequest,
    FetchRequest,
    UpdateRequest,
    ExtensionRequest,
}

impl OutboundOperation {
    pub const fn kind(&self) -> OutboundOperationKind {
        match self {
            Self::ModelRequest { .. } => OutboundOperationKind::Model,
            Self::SearchRequest => OutboundOperationKind::Search,
            Self::FetchRequest => OutboundOperationKind::Fetch,
            Self::UpdateRequest => OutboundOperationKind::Update,
            Self::ExtensionRequest => OutboundOperationKind::Extension,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PolicyGuard;

impl PolicyGuard {
    pub fn authorize_outbound(
        &self,
        policy: &QualityPolicy,
        operation: &OutboundOperation,
    ) -> AppResult<()> {
        Err(ApplicationError::OutboundDenied {
            operation: operation.kind(),
            privacy_boundary: policy.privacy_boundary,
        })
    }

    pub fn scaffold_policy_summary(&self, policy: &QualityPolicy) -> PolicyCheckSummary {
        PolicyCheckSummary {
            privacy_boundary: policy.privacy_boundary,
            outbound_operations_allowed: false,
            outcome: PolicyCheckOutcome::NoOutboundOperationRequested,
        }
    }
}
